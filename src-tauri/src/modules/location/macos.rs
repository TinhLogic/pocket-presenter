// API tra tên nơi thay cho CLGeocoder chỉ có từ macOS 26, còn app hỗ trợ từ macOS 12
#![allow(deprecated)]

use super::{found, Located};
use crate::i18n::Lang;
use block2::RcBlock;
use objc2::rc::{autoreleasepool, Retained};
use objc2::AnyThread;
use objc2_core_location::{
    CLAuthorizationStatus, CLGeocoder, CLLocation, CLLocationManager, CLPlacemark,
};
use objc2_foundation::{NSArray, NSDate, NSError, NSLocale, NSRunLoop, NSString};
use std::{
    sync::{mpsc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

const FIX_TIMEOUT: Duration = Duration::from_secs(8);
const NAME_TIMEOUT: Duration = Duration::from_secs(5);
const PUMP_STEP: Duration = Duration::from_millis(200);
/// Vị trí hệ thống nhớ từ trước có thể là ở thành phố khác, nên chỉ nhận số liệu mới.
const MAX_FIX_AGE_SECONDS: f64 = 600.0;
const ACCURACY_METERS: f64 = 1000.0;

type Request = (Lang, oneshot::Sender<Located>);

/// CoreLocation trả kết quả qua run loop của luồng tạo ra nó, và hộp thoại xin quyền biến mất khi
/// đối tượng bị hủy, nên giữ nó sống trên một luồng riêng.
#[derive(Default)]
pub struct Locator {
    requests: OnceLock<mpsc::Sender<Request>>,
}

impl Locator {
    pub async fn locate(&self, lang: Lang) -> Located {
        let requests = self.requests.get_or_init(|| {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || serve(rx));
            tx
        });
        let (reply, answer) = oneshot::channel();
        if requests.send((lang, reply)).is_err() {
            return Located::Unavailable;
        }
        answer.await.unwrap_or(Located::Unavailable)
    }
}

fn serve(requests: mpsc::Receiver<Request>) {
    let manager = unsafe { CLLocationManager::new() };
    unsafe { manager.setDesiredAccuracy(ACCURACY_METERS) };
    loop {
        let waiting_for_answer = unsafe { manager.authorizationStatus() }
            == CLAuthorizationStatus::NotDetermined;
        let next = if waiting_for_answer {
            match requests.try_recv() {
                Ok(request) => Some(request),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        } else {
            match requests.recv() {
                Ok(request) => Some(request),
                Err(_) => return,
            }
        };
        autoreleasepool(|_| match next {
            Some((lang, reply)) => {
                let _ = reply.send(locate_now(&manager, lang));
            }
            None => pump(),
        });
    }
}

/// Cho run loop của luồng này chạy một nhịp để CoreLocation cập nhật trạng thái.
fn pump() {
    let started = Instant::now();
    let until = NSDate::dateWithTimeIntervalSinceNow(PUMP_STEP.as_secs_f64());
    NSRunLoop::currentRunLoop().runUntilDate(&until);
    // Run loop chưa có nguồn sự kiện nào thì trở về ngay, phải tự chờ để không chạy hết công suất
    std::thread::sleep(PUMP_STEP.saturating_sub(started.elapsed()));
}

fn pump_until<T>(timeout: Duration, mut read: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(value) = read() {
            return Some(value);
        }
        if Instant::now() >= deadline {
            return None;
        }
        pump();
    }
}

fn locate_now(manager: &CLLocationManager, lang: Lang) -> Located {
    // Người dùng có thể vừa bật hoặc tắt quyền trong lúc luồng này nằm chờ
    pump();
    if !unsafe { CLLocationManager::locationServicesEnabled_class() } {
        return Located::Unavailable;
    }
    match unsafe { manager.authorizationStatus() } {
        CLAuthorizationStatus::NotDetermined => {
            unsafe {
                manager.requestWhenInUseAuthorization();
                manager.startUpdatingLocation();
            }
            return Located::Asking;
        }
        CLAuthorizationStatus::Denied | CLAuthorizationStatus::Restricted => {
            return Located::Unavailable;
        }
        _ => {}
    }

    unsafe { manager.startUpdatingLocation() };
    let fix = pump_until(FIX_TIMEOUT, || {
        unsafe { manager.location() }.filter(|l| {
            -unsafe { l.timestamp() }.timeIntervalSinceNow() < MAX_FIX_AGE_SECONDS
        })
    });
    unsafe { manager.stopUpdatingLocation() };
    let Some(fix) = fix else {
        return Located::Unavailable;
    };
    let at = unsafe { fix.coordinate() };
    let name = place_name(at.latitude, at.longitude, lang).unwrap_or_default();
    found(name, at.latitude, at.longitude)
}

fn place_name(latitude: f64, longitude: f64, lang: Lang) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    let done = RcBlock::new(move |marks: *mut NSArray<CLPlacemark>, _: *mut NSError| {
        let mark = unsafe { marks.as_ref() }.and_then(|m| m.firstObject());
        let name = mark.and_then(|m| unsafe { m.locality().or_else(|| m.administrativeArea()) });
        let _ = tx.send(name.map(|n: Retained<NSString>| n.to_string()));
    });
    let place = unsafe {
        CLLocation::initWithLatitude_longitude(CLLocation::alloc(), latitude, longitude)
    };
    let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(lang.as_str()));
    let geocoder = unsafe { CLGeocoder::new() };
    unsafe {
        geocoder.reverseGeocodeLocation_preferredLocale_completionHandler(
            &place,
            Some(&locale),
            RcBlock::as_ptr(&done),
        );
    }
    pump_until(NAME_TIMEOUT, || rx.try_recv().ok()).flatten()
}
