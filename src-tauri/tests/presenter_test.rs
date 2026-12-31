use futures_util::{SinkExt, StreamExt};
use pocket_box_lib::{
    auth::{
        device_label, generate_otp_code, AuthConfig, AuthManager, ConsumeQrOutcome,
        DeviceCredential, PairingStatus, TrustedDeviceStore, VerifyOtpOutcome,
        TRUSTED_DEVICE_TTL_MS,
    },
    i18n::Lang,
    network::{classify_interface_label, discover_network_endpoints},
    pptx_parser::parse_pptx_bytes,
    server::{start_box_server, ServerOptions},
    slide_render::render_pptx_slide_svg,
    slide_svg::render_slide_preview_svg,
    types::{
        BatteryStatus, BoxStatus, ClientMessage, DeviceReport, MediaAction, MediaIssue,
        MediaIssueKind, MediaState, MediaTrack, NoteList, NoteParagraph, NoteRun, PlaybackStatus,
        SlideData, WeatherSnapshot,
    },
};
use reqwest::{redirect::Policy, Client, StatusCode};
use serde_json::{json, Value};
use std::{
    io::{Cursor, Write},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::time::timeout;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
};
use zip::{write::SimpleFileOptions, ZipWriter};

/// Bỏ qua các gói tin khác tới khi gặp đúng loại cần đọc.
async fn recv_message<S>(ws: &mut S, kind: &str) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    timeout(Duration::from_secs(3), async {
        loop {
            let msg = ws.next().await.unwrap().unwrap();
            let parsed: Value = serde_json::from_str(&msg.into_text().unwrap()).unwrap();
            if parsed["type"] == kind {
                return parsed;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {kind} message"))
}

async fn recv_close_code<S>(ws: &mut S) -> u16
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    timeout(Duration::from_secs(3), async {
        loop {
            if let Message::Close(Some(frame)) = ws.next().await.unwrap().unwrap() {
                return u16::from(frame.code);
            }
        }
    })
    .await
    .expect("socket must be closed")
}

fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default();
        for (path, content) in entries {
            zip.start_file(*path, opts).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

fn escape_xml_test(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_minimal_pptx(slides: &[(&str, &[&str], &str)]) -> Vec<u8> {
    let mut files: Vec<(String, String)> = Vec::new();

    let mut sld_ids = String::new();
    let mut pres_rels = String::new();

    for (i, (title, bullets, notes)) in slides.iter().enumerate() {
        let idx = i + 1;
        sld_ids.push_str(&format!(
            r#"<p:sldId id="{}" r:id="rIdSlide{}"/>"#,
            255 + idx,
            idx
        ));
        pres_rels.push_str(&format!(
            r#"<Relationship Id="rIdSlide{idx}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{idx}.xml"/>"#
        ));

        let bullet_ps: String = bullets
            .iter()
            .map(|b| format!("<a:p><a:r><a:t>{}</a:t></a:r></a:p>", escape_xml_test(b)))
            .collect();

        let slide_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree>
    <p:sp>
      <p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
      <p:txBody><a:p><a:r><a:t>{title_esc}</a:t></a:r></a:p></p:txBody>
    </p:sp>
    <p:sp>
      <p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr>
      <p:txBody>{bullet_ps}</p:txBody>
    </p:sp>
    <p:sp>
      <p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr>
      <p:txBody><a:p><a:r><a:t>{idx}</a:t></a:r></a:p></p:txBody>
    </p:sp>
  </p:spTree></p:cSld>
</p:sld>"#,
            title_esc = escape_xml_test(title),
            bullet_ps = bullet_ps,
            idx = idx
        );
        files.push((format!("ppt/slides/slide{}.xml", idx), slide_xml));

        let slide_rels = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rIdNotes1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide{idx}.xml"/>
</Relationships>"#
        );
        files.push((
            format!("ppt/slides/_rels/slide{}.xml.rels", idx),
            slide_rels,
        ));

        let note_ps: String = notes
            .lines()
            .map(|line| format!("<a:p><a:r><a:t>{}</a:t></a:r></a:p>", escape_xml_test(line)))
            .collect();
        let notes_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notes xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree>
    <p:sp>
      <p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr>
      <p:txBody>{note_ps}</p:txBody>
    </p:sp>
    <p:sp>
      <p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr>
      <p:txBody><a:p><a:r><a:t>{idx}</a:t></a:r></a:p></p:txBody>
    </p:sp>
  </p:spTree></p:cSld>
</p:notes>"#
        );
        files.push((format!("ppt/notesSlides/notesSlide{}.xml", idx), notes_xml));
    }

    files.push((
        "ppt/presentation.xml".to_string(),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <p:sldIdLst>{}</p:sldIdLst>
</p:presentation>"#,
            sld_ids
        ),
    ));
    files.push((
        "ppt/_rels/presentation.xml.rels".to_string(),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#,
            pres_rels
        ),
    ));

    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, c)| (p.as_str(), c.as_str()))
        .collect();
    build_zip(&refs)
}

#[test]
fn pptx_parser_skips_canva_counter_badges() {
    let fake_canva_pptx = build_zip(&[(
        "ppt/slides/slide1.xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree>
    <p:sp><p:txBody><a:p><a:r><a:t>#1</a:t></a:r></a:p></p:txBody></p:sp>
    <p:sp><p:txBody><a:p><a:r><a:t>#2</a:t></a:r></a:p></p:txBody></p:sp>
    <p:sp><p:txBody><a:p><a:r><a:t>Nghiên cứu SeMalBERT</a:t></a:r></a:p></p:txBody></p:sp>
    <p:sp><p:txBody><a:p><a:r><a:t>Tác giả: Nguyễn Duy Tính</a:t></a:r></a:p></p:txBody></p:sp>
  </p:spTree></p:cSld>
</p:sld>"#,
    )]);

    let slides = parse_pptx_bytes(&fake_canva_pptx).expect("parse canva pptx");
    assert_eq!(slides.len(), 1);
    assert_eq!(slides[0].title, "Nghiên cứu SeMalBERT");
    assert_eq!(slides[0].body_lines, vec!["Tác giả: Nguyễn Duy Tính"]);
}

#[test]
fn pptx_parser_extracts_vietnamese_slides_and_notes_without_sld_num() {
    let pptx_bytes = build_minimal_pptx(&[
        (
            "Mở đầu & Đặt vấn đề",
            &["Ý chính số 1", "Ý chính số 2"],
            "Xin chào mọi người.\nĐoạn nhắc bài số một có ký tự <đặc biệt> & dấu nháy \"kép\".",
        ),
        (
            "Giải pháp kiến trúc",
            &["Đồng bộ WebSocket < 50ms"],
            "Nhấn mạnh ưu điểm không cướp focus cửa sổ khi họp Zoom.",
        ),
    ]);

    let slides = parse_pptx_bytes(&pptx_bytes).expect("parse minimal pptx");
    assert_eq!(slides.len(), 2);
    assert_eq!(slides[0].index, 1);
    assert_eq!(slides[0].title, "Mở đầu & Đặt vấn đề");
    assert_eq!(slides[0].body_lines, vec!["Ý chính số 1", "Ý chính số 2"]);
    assert!(slides[0].notes.contains("Xin chào mọi người."));
    assert!(slides[0]
        .notes
        .contains("<đặc biệt> & dấu nháy \"kép\""));
    assert!(!slides[0].notes.ends_with("\n1"));
}

#[test]
fn pptx_parser_keeps_bold_and_lists_in_notes() {
    let notes = r#"<p:notes xmlns:a="a" xmlns:p="p"><p:cSld><p:spTree><p:sp>
<p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:bodyPr/><a:lstStyle/>
<a:p><a:r><a:rPr lang="vi-VN" dirty="0"/><a:t>Nhớ nhắc </a:t></a:r><a:r><a:rPr lang="vi-VN" b="1" dirty="0"/><a:t> doanh thu </a:t></a:r><a:r><a:t>quý &amp; năm</a:t></a:r><a:endParaRPr b="1"/></a:p>
<a:p><a:pPr marL="171450" indent="-171450"><a:buFont typeface="Arial"/><a:buChar char="•"/></a:pPr><a:r><a:rPr b="0"/><a:t>Ý một</a:t></a:r></a:p>
<a:p><a:pPr marL="685800" lvl='1' indent="-228600"><a:buAutoNum type='alphaLcParenR' startAt='3'/></a:pPr><a:r><a:t>Ý con</a:t></a:r></a:p>
<a:p><a:pPr><a:buNone/></a:pPr><a:r><a:t/></a:r><a:r><a:t>Kết</a:t></a:r></a:p>
</p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#;
    let pptx = build_zip(&[
        ("ppt/slides/slide1.xml", "<p:sld/>"),
        (
            "ppt/slides/_rels/slide1.xml.rels",
            r#"<Relationships><Relationship Id="r1" Type="x/notesSlide" Target="../notesSlides/notesSlide1.xml"/></Relationships>"#,
        ),
        ("ppt/notesSlides/notesSlide1.xml", notes),
    ]);
    let slide = parse_pptx_bytes(&pptx).unwrap().remove(0);
    assert_eq!(
        slide.notes,
        "Nhớ nhắc doanh thu quý & năm\n\nÝ một\n\nÝ con\n\nKết"
    );

    let run = |text: &str, bold| NoteRun {
        text: text.to_string(),
        bold,
    };
    let para = |runs, list, level| NoteParagraph { runs, list, level };
    assert_eq!(
        slide.note_paragraphs,
        vec![
            para(
                vec![
                    run("Nhớ nhắc", false),
                    run(" doanh thu", true),
                    run(" quý & năm", false)
                ],
                None,
                0
            ),
            para(vec![run("Ý một", false)], Some(NoteList::Bullet), 0),
            para(
                vec![run("Ý con", false)],
                Some(NoteList::Number {
                    start: 3,
                    format: 'a'
                }),
                1
            ),
            para(vec![run("Kết", false)], None, 0),
        ]
    );

    let plain = build_minimal_pptx(&[("Tiêu đề", &["A"], "Không định dạng")]);
    assert!(parse_pptx_bytes(&plain).unwrap()[0].note_paragraphs.is_empty());
}

fn build_visual_pptx() -> Vec<u8> {
    let slide = r#"<p:sld xmlns:a="a" xmlns:p="p" xmlns:r="r"><p:cSld>
<p:bg><p:bgPr><a:solidFill><a:srgbClr val="102030"/></a:solidFill></p:bgPr></p:bg><p:spTree>
<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g"/></p:nvGrpSpPr>
<p:grpSpPr><a:xfrm><a:off x="1270000" y="0"/><a:ext cx="2540000" cy="2540000"/><a:chOff x="0" y="0"/><a:chExt cx="1270000" cy="1270000"/></a:xfrm></p:grpSpPr>
<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:nvPr/></p:nvSpPr>
<p:spPr><a:xfrm><a:off x="127000" y="0"/><a:ext cx="635000" cy="127000"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="AA0000"/></a:solidFill></p:spPr>
<p:txBody><a:bodyPr/><a:p><a:r><a:rPr sz="2000" b="1"><a:latin typeface="x&quot;;background:url(//evil)"/></a:rPr><a:t>&lt;script&gt;alert(1)&lt;/script&gt; Xin chào</a:t></a:r></a:p></p:txBody></p:sp></p:grpSp>
<p:pic><p:nvPicPr><p:cNvPr id="3" name="i"/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId7"/></p:blipFill>
<p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm></p:spPr></p:pic>
</p:spTree></p:cSld></p:sld>"#;
    build_zip(&[
        ("ppt/slides/slide1.xml", slide),
        (
            "ppt/slides/_rels/slide1.xml.rels",
            r#"<Relationships><Relationship Id="rId7" Type="x/image" Target="../media/image1.png"/></Relationships>"#,
        ),
        ("ppt/media/image1.png", "fake-png"),
    ])
}

#[test]
fn pptx_slide_renders_background_group_picture_and_escapes_text() {
    let deck = build_visual_pptx();
    let svg = render_pptx_slide_svg(Cursor::new(&deck), 1, Lang::Vi).expect("render slide");

    assert!(svg.contains(r##"fill="#102030""##));
    // Hình trong group scale 2x: x = 100 + 10*2, w = 50*2
    assert!(svg.contains(r#"<rect x="120.00" y="0.00" width="100.00" height="20.00""#));
    assert!(svg.contains("data:image/png;base64,ZmFrZS1wbmc="));
    assert!(svg.contains("&lt;script&gt;alert(1)&lt;/script&gt; Xin chào"));
    assert!(!svg.contains("<script"));
    assert!(!svg.contains("url(//evil"));

    assert!(render_pptx_slide_svg(Cursor::new(&deck), 0, Lang::Vi).is_none());
    assert!(render_pptx_slide_svg(Cursor::new(&deck), 2, Lang::Vi).is_none());
    assert!(render_pptx_slide_svg(Cursor::new(b"not a zip"), 1, Lang::Vi).is_none());
    // Không có tọa độ hình thì trả None để server dùng bản xem trước dạng chữ
    let unpositioned = build_minimal_pptx(&[("Tiêu đề", &["A"], "")]);
    assert!(render_pptx_slide_svg(Cursor::new(&unpositioned), 1, Lang::Vi).is_none());
}

#[test]
fn slide_svg_escapes_xss_payloads() {
    let svg = render_slide_preview_svg(
        &SlideData {
            index: 1,
            title: "<script>alert(\"xss\")</script>".to_string(),
            body_lines: vec!["<img src=x onerror=alert(1)>".to_string()],
            notes: String::new(),
            note_paragraphs: Vec::new(),
            preview_url: "/api/slides/test/1.svg".to_string(),
        },
        3,
        "Deck & <Test>",
        Lang::Vi,
    );

    assert!(!svg.contains("<script>"));
    assert!(!svg.contains("<img "));
    assert!(svg.contains("&lt;script&gt;"));
    assert!(svg.contains("Deck &amp; &lt;Test&gt;"));
}

#[tokio::test]
async fn server_2fa_qr_otp_pairing_range_206_and_websocket_sync() {
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-test-{}", std::process::id()));
    let quit_called = Arc::new(AtomicBool::new(false));
    let quit_flag = quit_called.clone();

    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig {
            initial_otp: Some("246800".to_string()),
            ..AuthConfig::default()
        },
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        clock_fn: None,
        on_quit_requested: Some(Arc::new(move || {
            quit_flag.store(true, Ordering::SeqCst);
        })),
        ..ServerOptions::default()
    })
    .await
    .expect("start server");

    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();

    // 0. Trước khi quét QR, /api/host/info không được lộ OTP
    let host_initial: Value = client
        .get(format!("{}/api/host/info", base_url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(host_initial["pairingStatus"], "active");
    assert_eq!(host_initial["otpRequested"], false);
    assert!(host_initial["pin"].is_null());
    assert!(host_initial["qrDataUrl"]
        .as_str()
        .unwrap_or("")
        .starts_with("data:image/svg+xml;base64,"));

    // 1. Nhập OTP khi chưa quét QR bị chặn 403 (qrRequired)
    let otp_without_qr = client
        .post(format!("{}/api/auth", base_url))
        .json(&json!({ "otp": "246800" }))
        .send()
        .await
        .unwrap();
    assert_eq!(otp_without_qr.status(), StatusCode::FORBIDDEN);
    let body_no_qr: Value = otp_without_qr.json().await.unwrap();
    assert_eq!(body_no_qr["qrRequired"], true);

    // 2. HEAD không làm cháy QR; GET lần 1 cấp pb_qr_challenge và khóa QR
    let first_qr_token = server.get_auth_snapshot().await.qr_token;
    let head_res = client
        .head(format!("{}/?auth={}", base_url, first_qr_token))
        .send()
        .await
        .unwrap();
    assert_eq!(head_res.status(), StatusCode::OK);
    assert!(head_res.headers().get("set-cookie").is_none());

    let qr_res = client
        .get(format!("{}/?auth={}", base_url, first_qr_token))
        .send()
        .await
        .unwrap();
    assert_eq!(qr_res.status(), StatusCode::FOUND);
    assert_eq!(qr_res.headers().get("location").unwrap(), "/");
    let qr_cookie_hdr = qr_res
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(qr_cookie_hdr.contains("pb_qr_challenge="));
    assert!(!qr_cookie_hdr.contains("pb_session="));
    let challenge_cookie = qr_cookie_hdr.split(';').next().unwrap().to_string();

    // Máy thứ 2 quét lại QR đó bị chặn 410 Gone ngay lập tức
    let second_qr_res = client
        .get(format!("{}/?auth={}", base_url, first_qr_token))
        .send()
        .await
        .unwrap();
    assert_eq!(second_qr_res.status(), StatusCode::GONE);
    let second_html = second_qr_res.text().await.unwrap();
    assert!(second_html.contains("Mã QR này đã được dùng"));

    // Host info lúc này trả OTP để hiện Modal
    let host_claimed: Value = client
        .get(format!("{}/api/host/info", base_url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(host_claimed["pairingStatus"], "qr_claimed");
    assert_eq!(host_claimed["otpRequested"], true);
    assert_eq!(host_claimed["qrUsed"], true);
    assert!(host_claimed["qrDataUrl"].is_null());
    assert_eq!(host_claimed["pin"], "246800");

    // Điện thoại bấm yêu cầu hiện lại Modal OTP trên Host qua WebSocket
    let (mut host_ws, _) = connect_async(format!("ws://127.0.0.1:{}/ws?role=host", server.port))
        .await
        .expect("connect host ws");
    let _init_host_msg = timeout(Duration::from_secs(3), host_ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let req_display = client
        .post(format!("{}/api/auth/request-otp-display", base_url))
        .header("Cookie", &challenge_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(req_display.status(), StatusCode::OK);

    let reopen_frame = timeout(Duration::from_secs(3), host_ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let reopen_json: Value = serde_json::from_str(&reopen_frame.into_text().unwrap()).unwrap();
    assert_eq!(reopen_json["type"], "auth_updated");
    assert_eq!(reopen_json["reopenOtpModal"], true);
    let _ = host_ws.close(None).await;

    // 3. Nhập sai OTP -> 401
    let bad_auth = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge_cookie)
        .json(&json!({ "otp": "000000" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_auth.status(), StatusCode::UNAUTHORIZED);

    // 4. Nhập đúng OTP -> 200, cấp pb_session HttpOnly; SameSite=Strict và khóa cặp QR + OTP
    let good_auth = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge_cookie)
        .json(&json!({ "otp": "246800" }))
        .send()
        .await
        .unwrap();
    assert_eq!(good_auth.status(), StatusCode::OK);

    let session_set_cookie = good_auth
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("pb_session="))
        .expect("pb_session cookie")
        .to_string();
    assert!(session_set_cookie.contains("HttpOnly"));
    assert!(session_set_cookie.contains("SameSite=Strict"));
    let session_cookie = session_set_cookie.split(';').next().unwrap().to_string();

    let host_locked: Value = client
        .get(format!("{}/api/host/info", base_url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(host_locked["pairingStatus"], "locked");
    assert!(host_locked["pin"].is_null());
    assert!(host_locked["qrDataUrl"].is_null());
    assert_eq!(host_locked["state"]["source"], "empty");
    assert_eq!(host_locked["state"]["totalSlides"], 0);

    // 5. Kiểm tra HTTP Range 206 cho /keepawake.mp4 và CSP cho /apple-touch-icon.png
    let video_res = client
        .get(format!("{}/keepawake.mp4", base_url))
        .header("Range", "bytes=0-63")
        .send()
        .await
        .unwrap();
    assert_eq!(video_res.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(video_res.headers().get("accept-ranges").unwrap(), "bytes");
    assert_eq!(video_res.bytes().await.unwrap().len(), 64);

    let icon_res = client
        .get(format!("{}/apple-touch-icon.png", base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(icon_res.status(), StatusCode::OK);
    assert_eq!(icon_res.headers().get("content-type").unwrap(), "image/png");
    assert!(icon_res
        .headers()
        .get("content-security-policy")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("frame-ancestors 'self'"));
    let icon_bytes = icon_res.bytes().await.unwrap();
    assert!(icon_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let svg_icon_res = client
        .get(format!("{}/icon.svg", base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(svg_icon_res.status(), StatusCode::OK);
    let svg_icon_text = svg_icon_res.text().await.unwrap();
    assert!(svg_icon_text.contains("<svg"));
    assert!(svg_icon_text.contains("id=\"screenClip\""));
    assert!(svg_icon_text.contains("id=\"beam\""));

    for png_path in ["/favicon-32x32.png", "/icon-192.png", "/icon-512.png"] {
        let res = client.get(format!("{}{}", base_url, png_path)).send().await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers().get("content-type").unwrap(), "image/png");
        let bytes = res.bytes().await.unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    // 6. Upload .pptx và kiểm tra đồng bộ điều khiển slide qua WebSocket
    let sample_pptx = build_minimal_pptx(&[
        ("Trang Một", &["A"], "Ghi chú trang 1"),
        ("Trang Hai", &["B"], "Ghi chú trang 2"),
        ("Trang Ba", &["C"], "Ghi chú trang 3"),
    ]);

    let upload_res = client
        .post(format!("{}/api/host/upload-pptx", base_url))
        .header("Content-Type", "application/octet-stream")
        .header("X-File-Name", "bai-thuyet-trinh.pptx")
        .body(sample_pptx)
        .send()
        .await
        .unwrap();
    assert_eq!(upload_res.status(), StatusCode::OK);

    let mut ws_req = format!("ws://127.0.0.1:{}/ws", server.port)
        .into_client_request()
        .unwrap();
    ws_req
        .headers_mut()
        .insert("Cookie", session_cookie.parse().unwrap());
    let (mut ws, _) = connect_async(ws_req).await.expect("connect device ws");

    async fn recv_state<S>(ws: &mut S) -> Value
    where
        S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
    {
        recv_message(ws, "state").await["state"].clone()
    }

    let init_state = recv_state(&mut ws).await;
    assert_eq!(init_state["source"], "pptx-file");
    assert_eq!(init_state["totalSlides"], 3);
    assert_eq!(init_state["currentSlide"], 1);

    ws.send(Message::Text(json!({ "type": "next" }).to_string()))
        .await
        .unwrap();
    let after_next = recv_state(&mut ws).await;
    assert_eq!(after_next["currentSlide"], 2);
    assert_eq!(after_next["slides"][1]["notes"], "Ghi chú trang 2");

    ws.send(Message::Text(
        json!({ "type": "goto", "slide": 3 }).to_string(),
    ))
    .await
    .unwrap();
    let after_goto = recv_state(&mut ws).await;
    assert_eq!(after_goto["currentSlide"], 3);

    ws.send(Message::Text(
        json!({ "type": "toggle_black" }).to_string(),
    ))
    .await
    .unwrap();
    let after_black = recv_state(&mut ws).await;
    assert_eq!(after_black["screenMode"], "black");

    let _ = ws.close(None).await;

    // 7. Kiểm tra endpoint tắt ứng dụng Desktop (/api/host/quit-app)
    let quit_res = client
        .post(format!("{}/api/host/quit-app", base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(quit_res.status(), StatusCode::OK);
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(quit_called.load(Ordering::SeqCst));

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[tokio::test]
async fn server_otp_lockout_ttl_expiry_cswsh_and_single_session_enforcement() {
    let fake_now = Arc::new(AtomicU64::new(1_700_000_000_000));
    let clock_clone = fake_now.clone();

    let otp_sample = generate_otp_code(6);
    assert_eq!(otp_sample.len(), 6);
    assert!(otp_sample.chars().all(|c| c.is_ascii_digit()));

    let cache_dir = std::env::temp_dir().join(format!("pb-rust-sec-{}", std::process::id()));
    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig {
            initial_otp: Some("654321".to_string()),
            otp_ttl_ms: 30_000,
            max_otp_attempts_per_ip: 3,
            ip_lockout_ms: 60_000,
            max_total_otp_failures: 4,
            session_ttl_ms: 12 * 60 * 60 * 1000,
        },
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        clock_fn: Some(Arc::new(move || clock_clone.load(Ordering::SeqCst))),
        on_quit_requested: None,
        ..ServerOptions::default()
    })
    .await
    .expect("start security test server");

    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();

    // Quét QR cặp 1
    let qr1 = server.get_auth_snapshot().await.qr_token;
    let scan1 = client
        .get(format!("{}/?auth={}", base_url, qr1))
        .send()
        .await
        .unwrap();
    assert_eq!(scan1.status(), StatusCode::FOUND);
    let challenge1 = scan1
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 1. Nhập sai 2 lần -> 401, lần 3 -> 429 + Retry-After: 60
    for i in 1..=2 {
        let res = client
            .post(format!("{}/api/auth", base_url))
            .header("Cookie", &challenge1)
            .json(&json!({ "otp": "111111" }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        let body: Value = res.json().await.unwrap();
        assert_eq!(body["remainingAttempts"], 3 - i);
    }

    let locked_res = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge1)
        .json(&json!({ "otp": "111111" }))
        .send()
        .await
        .unwrap();
    assert_eq!(locked_res.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(locked_res.headers().get("retry-after").unwrap(), "60");

    // Kể cả nhập đúng trong lúc bị khóa vẫn bị chặn 429
    let still_locked = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge1)
        .json(&json!({ "otp": "654321" }))
        .send()
        .await
        .unwrap();
    assert_eq!(still_locked.status(), StatusCode::TOO_MANY_REQUESTS);

    // 2. Sau 61s: hết hạn khóa IP nhưng quá TTL 30s -> tự xoay sang cặp QR + OTP mới
    fake_now.fetch_add(61_000, Ordering::SeqCst);
    let expired_res = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge1)
        .json(&json!({ "otp": "654321" }))
        .send()
        .await
        .unwrap();
    assert_eq!(expired_res.status(), StatusCode::UNAUTHORIZED);
    let expired_body: Value = expired_res.json().await.unwrap();
    assert_eq!(expired_body["otpExpired"], true);

    let snap2 = server.get_auth_snapshot().await;
    assert_ne!(snap2.qr_token, qr1);
    assert_ne!(snap2.otp.as_deref(), Some("654321"));

    // Challenge cũ không dùng được cho cặp mới
    let stale_try = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge1)
        .json(&json!({ "otp": snap2.otp.clone().unwrap() }))
        .send()
        .await
        .unwrap();
    assert_eq!(stale_try.status(), StatusCode::FORBIDDEN);

    // 3. Quét QR2 + OTP2 -> kiểm tra chặn CSWSH Origin lạ và thu hồi phiên đơn lẻ (đóng WS 4001)
    let scan2 = client
        .get(format!("{}/?auth={}", base_url, snap2.qr_token))
        .send()
        .await
        .unwrap();
    let challenge2 = scan2
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let auth2 = client
        .post(format!("{}/api/auth", base_url))
        .header("Cookie", &challenge2)
        .json(&json!({ "otp": snap2.otp.unwrap() }))
        .send()
        .await
        .unwrap();
    assert_eq!(auth2.status(), StatusCode::OK);
    let session2 = auth2
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("pb_session="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // CSWSH Origin lạ phải bị chặn 403
    let mut evil_req = format!("ws://127.0.0.1:{}/ws", server.port)
        .into_client_request()
        .unwrap();
    evil_req
        .headers_mut()
        .insert("Cookie", session2.parse().unwrap());
    evil_req
        .headers_mut()
        .insert("Origin", "https://evil.example".parse().unwrap());
    let evil_err = connect_async(evil_req).await.unwrap_err();
    match evil_err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => {
            assert_eq!(resp.status(), 403);
        }
        other => panic!("Expected HTTP 403 on CSWSH, got {:?}", other),
    }

    // Kết nối WS hợp lệ rồi gọi /api/host/revoke-sessions -> nhận mã đóng 4001
    let mut valid_req = format!("ws://127.0.0.1:{}/ws", server.port)
        .into_client_request()
        .unwrap();
    valid_req
        .headers_mut()
        .insert("Cookie", session2.parse().unwrap());
    let (mut valid_ws, _) = connect_async(valid_req).await.expect("valid ws");
    let _ = timeout(Duration::from_secs(3), valid_ws.next())
        .await
        .unwrap();

    let revoke_res = client
        .post(format!("{}/api/host/revoke-sessions", base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(revoke_res.status(), StatusCode::OK);

    assert_eq!(recv_close_code(&mut valid_ws).await, 4001);

    let snap3 = server.get_auth_snapshot().await;
    assert_eq!(snap3.active_sessions, 0);
    assert_eq!(snap3.pairing_status, PairingStatus::Active);

    // QR2 cũ vẫn bị khóa 410 Gone
    let old_qr_res = client
        .get(format!("{}/?auth={}", base_url, snap2.qr_token))
        .send()
        .await
        .unwrap();
    assert_eq!(old_qr_res.status(), StatusCode::GONE);

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[tokio::test]
async fn macos_host_vibrancy_isolated_from_phone_black_theme() {
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-vibrancy-{}", std::process::id()));
    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig::default(),
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        clock_fn: None,
        on_quit_requested: None,
        ..ServerOptions::default()
    })
    .await
    .expect("start vibrancy test server");

    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::new();

    // 1. Giao diện điện thoại (/) giữ nguyên nền đen OLED/IPS, không gắn cờ vibrancy của macOS
    let phone_res = client.get(format!("{}/", base_url)).send().await.unwrap();
    assert_eq!(phone_res.status(), StatusCode::OK);
    let phone_csp = phone_res
        .headers()
        .get("content-security-policy")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(phone_csp.contains("connect-src 'self' ipc: http://ipc.localhost ws: wss:"));
    let phone_html = phone_res.text().await.unwrap();
    assert!(!phone_html.contains("data-macos-vibrancy"));
    assert!(!phone_html.contains("hostTitlebarDrag"));
    assert!(!phone_html.contains("id=\"btnFullscreen\""));
    assert!(phone_html.contains("id=\"dockTooltip\""));
    assert!(phone_html.contains("id=\"pinInput\"") && phone_html.contains("autofocus"));

    let app_js = client
        .get(format!("{}/app.js", base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(app_js.contains("oled: '#000000'"));
    assert!(app_js.contains("dark: '#111316'"));
    assert!(!app_js.contains("data-macos-vibrancy"));
    assert!(app_js.contains("focusOtpInput"));
    assert!(app_js.contains("showDockTooltip"));
    assert!(app_js.contains("isIpadDevice"));
    assert!(app_js.contains("maxTouchPoints"));
    assert!(app_js.contains("isIosDevice && !isIpadDevice ? 'oled' : 'dark'"));
    assert!(app_js.contains("if (!pinOverlay.hidden)"));

    // 2. Trang điều phối trên Mac (/host) chỉ bật data-macos-vibrancy khi có ?desktop=1
    let host_html = client
        .get(format!("{}/host", base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(host_html.contains("id=\"hostTitlebarDrag\""));
    assert!(host_html.contains("data-tauri-drag-region"));
    assert!(host_html.contains("host-sidebar"));
    assert!(host_html.contains("host-content"));
    assert!(host_html.contains("id=\"hostSourceStatus\""));
    assert!(!host_html.contains("hostStatusDot"));
    assert!(!host_html.contains("hostBtnQuitApp"));
    assert!(!host_html.contains("adb reverse"));
    assert!(!host_html.contains("hostAdbCommand"));
    assert!(!host_html.contains("usbStatusHint"));

    let host_js = client
        .get(format!("{}/host.js", base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(host_js.contains("get('desktop') === '1'"));
    assert!(host_js.contains("setAttribute('data-macos-vibrancy', 'true')"));
    assert!(host_js.contains("setAttribute('data-desktop-platform', 'windows')"));
    assert!(!host_js.contains("adb reverse"));
    assert!(!host_js.contains("${ep.url}"));
    assert!(!host_js.contains("Cáp USB"));

    // 3. Kiểm tra danh sách mạng không lộ tên interface kỹ thuật (en0, bridge...)
    for ep in discover_network_endpoints(4321, "http", Lang::Vi) {
        assert!(!ep.label.contains("(en0)"));
        assert!(!ep.label.contains("(bridge"));
        assert!(!ep.label.contains(":4321"));
    }

    // 3. CSS áp dụng Đen khói trung tính + Vàng hổ phách (#D4A048) trên lưới 4px
    let styles_css = client
        .get(format!("{}/styles.css", base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(styles_css.contains("html[data-macos-vibrancy=\"true\"]"));
    assert!(styles_css.contains("html[data-desktop-platform=\"windows\"]"));
    assert!(styles_css.contains("--cue-accent: #d4a048;"));
    assert!(styles_css.contains("html[data-macos-vibrancy=\"true\"] .host-sidebar"));
    assert!(styles_css.contains("html[data-macos-vibrancy=\"true\"] .qr-box"));
    assert!(styles_css.contains("prefers-reduced-transparency: reduce"));
    assert!(styles_css.contains("@media (min-width: 768px) and (min-height: 521px)"));
    assert!(styles_css.contains("@media (orientation: landscape) and (min-width: 768px) and (min-height: 521px)"));

    let manifest = client
        .get(format!("{}/manifest.webmanifest", base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(manifest.contains("iPad"));

    assert_eq!(
        classify_interface_label("bridge100", "192.168.2.1", Lang::Vi),
        ("Hotspot / USB macOS", 0)
    );
    assert_eq!(
        classify_interface_label("en7", "172.20.10.2", Lang::Vi),
        ("Hotspot USB (iPhone / iPad)", 0)
    );
    assert_eq!(
        classify_interface_label("Local Area Connection* 10", "192.168.137.1", Lang::Vi),
        ("Hotspot Windows", 0)
    );
    assert_eq!(
        classify_interface_label("Wi-Fi", "192.168.1.50", Lang::Vi),
        ("Wi-Fi / LAN chính", 1)
    );
    assert_eq!(
        classify_interface_label("en0", "192.168.1.10", Lang::Vi),
        ("Wi-Fi / LAN chính", 1)
    );

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[test]
fn auth_binds_otp_and_session_to_client_ip_and_challenge_timestamp() {
    let t0 = 1_700_000_000_000u64;
    let mut mgr = AuthManager::new(
        AuthConfig {
            initial_otp: Some("135790".to_string()),
            otp_ttl_ms: 5 * 60 * 1000,
            ..AuthConfig::default()
        },
        t0,
    );

    let (snap_init, _) = mgr.get_snapshot(t0);
    let challenge = match mgr.consume_qr_token(&snap_init.qr_token, "10.97.45.10", t0 + 1_000) {
        (
            ConsumeQrOutcome::Success {
                challenge_token: Some(tok),
                ..
            },
            false,
        ) => tok,
        other => panic!("Expected QR consume success, got {:?}", other),
    };

    // Cửa sổ OTP sau khi quét QR bị giới hạn 3 phút kể từ lúc quét (t0 + 1s + 180s)
    let (snap_claimed, rotated) = mgr.get_snapshot(t0 + 1_000);
    assert!(!rotated);
    assert_eq!(snap_claimed.otp_expires_at_ms, t0 + 1_000 + 3 * 60 * 1000);

    // IP khác dù có cookie challenge & OTP đúng vẫn bị chặn NetworkMismatch
    assert!(!mgr
        .has_active_qr_challenge(Some(&challenge), "10.97.45.99", t0 + 2_000)
        .0);
    match mgr.verify_otp("135790", Some(&challenge), "10.97.45.99", t0 + 2_000) {
        (VerifyOtpOutcome::NetworkMismatch, false) => {}
        other => panic!("Expected NetworkMismatch from different IP, got {:?}", other),
    }

    // Đúng IP nhưng vượt quá cửa sổ timestamp 3 phút -> Expired + xoay cặp mới
    let mut mgr_expired = AuthManager::new(
        AuthConfig {
            initial_otp: Some("246810".to_string()),
            otp_ttl_ms: 5 * 60 * 1000,
            ..AuthConfig::default()
        },
        t0,
    );
    let qr_exp = mgr_expired.get_snapshot(t0).0.qr_token;
    let ch_exp = match mgr_expired.consume_qr_token(&qr_exp, "10.97.45.10", t0 + 1_000) {
        (
            ConsumeQrOutcome::Success {
                challenge_token: Some(tok),
                ..
            },
            false,
        ) => tok,
        other => panic!("Expected QR consume success, got {:?}", other),
    };
    match mgr_expired.verify_otp(
        "246810",
        Some(&ch_exp),
        "10.97.45.10",
        t0 + 1_000 + 3 * 60 * 1000,
    ) {
        (VerifyOtpOutcome::Expired, true) => {}
        other => panic!("Expected challenge window Expired, got {:?}", other),
    }

    // Đúng IP + trong cửa sổ thời gian -> cấp session gắn chặt IP đó
    let session_tok = match mgr.verify_otp("135790", Some(&challenge), "10.97.45.10", t0 + 5_000) {
        (VerifyOtpOutcome::Success { session_token, .. }, true) => session_token,
        other => panic!("Expected OTP success, got {:?}", other),
    };
    assert!(mgr.verify_session_token(Some(&session_tok), "10.97.45.10", t0 + 6_000));
    assert!(!mgr.verify_session_token(Some(&session_tok), "10.97.45.99", t0 + 6_000));

    // Quét QR sát thời điểm hết hạn 5 phút vẫn phải gia hạn đủ 3 phút nhập OTP
    let mut mgr_late = AuthManager::new(
        AuthConfig {
            initial_otp: Some("987654".to_string()),
            otp_ttl_ms: 5 * 60 * 1000,
            ..AuthConfig::default()
        },
        t0,
    );
    let qr_late = mgr_late.get_snapshot(t0).0.qr_token;
    let scan_late_at = t0 + 4 * 60 * 1000 + 58_000;
    let ch_late = match mgr_late.consume_qr_token(&qr_late, "10.97.45.10", scan_late_at) {
        (
            ConsumeQrOutcome::Success {
                challenge_token: Some(tok),
                ..
            },
            false,
        ) => tok,
        other => panic!("Expected late QR consume success, got {:?}", other),
    };
    let (snap_late, rotated_late) = mgr_late.get_snapshot(t0 + 5 * 60 * 1000 + 5_000);
    assert!(!rotated_late);
    assert_eq!(snap_late.pairing_status, PairingStatus::QrClaimed);
    assert_eq!(snap_late.otp_expires_at_ms, scan_late_at + 3 * 60 * 1000);
    match mgr_late.verify_otp(
        "987654",
        Some(&ch_late),
        "10.97.45.10",
        t0 + 5 * 60 * 1000 + 10_000,
    ) {
        (VerifyOtpOutcome::Success { .. }, true) => {}
        other => panic!("Expected OTP success within extended window, got {:?}", other),
    }
}

/// Điện thoại quét QR xong rồi rớt kết nối: popup OTP tự đóng và QR mới hiện ra để quét lại.
#[tokio::test]
async fn host_replaces_qr_when_scanned_device_goes_silent() {
    let fake_now = Arc::new(AtomicU64::new(1_700_000_000_000));
    let clock_clone = fake_now.clone();
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-silent-{}", std::process::id()));
    let server = start_box_server(ServerOptions {
        port: 0,
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        clock_fn: Some(Arc::new(move || clock_clone.load(Ordering::SeqCst))),
        ..ServerOptions::default()
    })
    .await
    .expect("start silent device test server");
    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let get_json = |path: &str, cookie: &str| {
        let req = client
            .get(format!("{base_url}{path}"))
            .header("Cookie", cookie);
        async move { req.send().await.unwrap().json::<Value>().await.unwrap() }
    };

    let old_qr = server.get_auth_snapshot().await.qr_token;
    let scan = client
        .get(format!("{base_url}/?auth={old_qr}"))
        .send()
        .await
        .unwrap();
    let set_cookie = scan.headers()["set-cookie"].to_str().unwrap();
    let challenge = set_cookie.split(';').next().unwrap().to_string();

    // Thiết bị còn báo về đều đặn thì giữ nguyên OTP, dù tổng thời gian đã quá 10 giây
    for _ in 0..3 {
        fake_now.fetch_add(9_000, Ordering::SeqCst);
        let session = get_json("/api/session", &challenge).await;
        assert_eq!(session["qrScanned"], true);
        let info = get_json("/api/host/info", "").await;
        assert_eq!(info["pairingStatus"], "qr_claimed");
        assert!(info["pin"].is_string());
    }

    // Request không kèm challenge không được tính là thiết bị còn kết nối
    fake_now.fetch_add(9_000, Ordering::SeqCst);
    get_json("/api/session", "").await;
    fake_now.fetch_add(1_000, Ordering::SeqCst);
    let info = get_json("/api/host/info", "").await;
    assert_eq!(info["pairingStatus"], "active");
    assert_eq!(info["qrUsed"], false);
    assert!(info["pin"].is_null());
    assert!(info["qrDataUrl"].is_string());

    // Thiết bị quay lại muộn phải quét mã mới; mã cũ vẫn chỉ dùng được một lần
    let late = get_json("/api/session", &challenge).await;
    assert_eq!(late["qrScanned"], false);
    let rescan_old = client
        .get(format!("{base_url}/?auth={old_qr}"))
        .send()
        .await
        .unwrap();
    assert_eq!(rescan_old.status(), StatusCode::GONE);
    let new_qr = server.get_auth_snapshot().await.qr_token;
    let rescan_new = client
        .get(format!("{base_url}/?auth={new_qr}"))
        .send()
        .await
        .unwrap();
    assert_eq!(rescan_new.status(), StatusCode::FOUND);

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[tokio::test]
async fn server_qr_uses_high_contrast_and_ignores_stale_base_url() {
    use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};

    let cache_dir = std::env::temp_dir().join(format!("pb-rust-qr-{}", std::process::id()));
    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig {
            initial_otp: Some("112233".to_string()),
            ..AuthConfig::default()
        },
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        clock_fn: None,
        on_quit_requested: None,
        ..ServerOptions::default()
    })
    .await
    .expect("start qr test server");

    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::new();

    // baseUrl giả / card mạng cũ đã mất phải rơi về endpoint thực tế đang hoạt động
    let info: Value = client
        .get(format!(
            "{}/api/host/info?baseUrl=http://192.0.2.250:4321",
            base_url
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let selected = info["selectedBaseUrl"].as_str().unwrap();
    assert!(!selected.contains("192.0.2.250"));

    // QR SVG chuẩn module tối (#141210) trên nền sáng (#F5F3EE)
    let qr_data_url = info["qrDataUrl"].as_str().unwrap();
    let b64 = qr_data_url.strip_prefix("data:image/svg+xml;base64,").unwrap();
    let svg_str = String::from_utf8(BASE64_STANDARD.decode(b64).unwrap()).unwrap();
    assert!(svg_str.contains("#141210"));
    assert!(svg_str.contains("#F5F3EE"));

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

fn has_vietnamese(s: &str) -> bool {
    s.chars().any(|c| ('À'..='ỹ').contains(&c))
}

fn placeholders(s: &str) -> Vec<String> {
    let re = regex::Regex::new(r"\{\w+\}").unwrap();
    let mut found: Vec<String> = re.find_iter(s).map(|m| m.as_str().to_string()).collect();
    found.sort();
    found
}

/// Chặn việc thêm chữ tiếng Việt lên giao diện mà quên bản dịch tiếng Anh.
#[test]
fn every_ui_string_has_an_english_translation() {
    use regex::Regex;
    use std::collections::{HashMap, HashSet};

    let entry = Regex::new(r#"(?m)^    '([^'\n]+)':\s+(?:'([^'\n]*)'|"([^"\n]*)"),$"#).unwrap();
    let mut english: HashMap<&str, &str> = HashMap::new();
    for c in entry.captures_iter(include_str!("../../public/i18n.js")) {
        let key = c.get(1).unwrap().as_str();
        let value = c.get(2).or(c.get(3)).unwrap().as_str();
        assert!(english.insert(key, value).is_none(), "duplicate key: {key}");
        assert!(!has_vietnamese(value), "untranslated value: {value}");
        assert_eq!(placeholders(key), placeholders(value), "placeholders: {key}");
    }
    assert!(english.len() > 100, "dictionary not parsed");

    let mut used: HashSet<String> = HashSet::new();

    let comment = Regex::new(r"(?s)<!--.*?-->").unwrap();
    let text = Regex::new(r#">([^<>]+)<|(?:aria-label|title|placeholder|alt)="([^"]*)""#).unwrap();
    for html in [
        include_str!("../../public/index.html"),
        include_str!("../../public/host.html"),
    ] {
        for c in text.captures_iter(&comment.replace_all(html, "")) {
            let raw = c.get(1).or(c.get(2)).unwrap().as_str();
            let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            // Tên ngôn ngữ trên nút chọn luôn viết bằng chính ngôn ngữ đó
            if has_vietnamese(&normalized) && normalized != "Tiếng Việt" {
                used.insert(normalized);
            }
        }
    }

    let literal = Regex::new(r"(\bt\(\s*)?'([^'\n]*)'").unwrap();
    for js in [
        include_str!("../../public/app.js"),
        include_str!("../../public/box.js"),
        include_str!("../../public/host.js"),
    ] {
        let code: String = js
            .lines()
            .filter(|l| !l.trim_start().starts_with(['/', '*']))
            .map(|l| format!("{l}\n"))
            .collect();
        for c in literal.captures_iter(&code) {
            if has_vietnamese(&c[2]) {
                assert!(c.get(1).is_some(), "not wrapped in t(): {}", &c[2]);
                used.insert(c[2].to_string());
            }
        }
        let leftover = literal.replace_all(&code, "");
        for line in leftover.lines() {
            assert!(!has_vietnamese(line), "use t('…') for UI text: {line}");
        }
    }

    for key in &used {
        assert!(english.contains_key(key.as_str()), "missing translation: {key}");
    }
    for key in english.keys() {
        assert!(used.contains(*key) || !has_vietnamese(key), "unused: {key}");
    }
}

#[test]
fn lang_follows_browser_preference_and_falls_back_to_host() {
    let pick = |h| Lang::from_accept_language(h, Lang::Vi);
    assert_eq!(pick(Some("vi-VN,vi;q=0.9,en;q=0.8")), Lang::Vi);
    assert_eq!(pick(Some("en-US,en;q=0.9,vi;q=0.8")), Lang::En);
    assert_eq!(pick(Some("fr-FR")), Lang::En);
    assert_eq!(pick(Some("vie")), Lang::En);
    for missing in [None, Some(""), Some("*"), Some("*;q=0.5")] {
        assert_eq!(Lang::from_accept_language(missing, Lang::Vi), Lang::Vi);
        assert_eq!(Lang::from_accept_language(missing, Lang::En), Lang::En);
    }
    assert_eq!(Lang::from_tag("vi_VN.UTF-8"), Lang::Vi);
    assert_eq!(Lang::parse_exact("en\n"), Some(Lang::En));
    assert_eq!(Lang::parse_exact("fr"), None);

    assert_eq!(
        classify_interface_label("en0", "192.168.1.10", Lang::En),
        ("Main Wi-Fi / LAN", 1)
    );
}

#[tokio::test]
async fn server_localizes_device_and_host_independently() {
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-lang-{}", std::process::id()));
    let changes = Arc::new(std::sync::Mutex::new(Vec::new()));
    let changes_cb = changes.clone();
    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig {
            initial_otp: Some("246800".to_string()),
            ..AuthConfig::default()
        },
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        on_language_changed: Some(Arc::new(move |lang| {
            changes_cb.lock().unwrap().push(lang);
        })),
        ..ServerOptions::default()
    })
    .await
    .expect("start language test server");
    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::builder().redirect(Policy::none()).build().unwrap();

    let page = |path: &'static str, accept: Option<&'static str>| {
        let mut req = client.get(format!("{base_url}{path}"));
        if let Some(a) = accept {
            req = req.header("accept-language", a);
        }
        async move { req.send().await.unwrap().text().await.unwrap() }
    };
    let set_language = |code: &'static str| {
        let req = client
            .post(format!("{base_url}/api/host/language"))
            .json(&json!({ "language": code }));
        async move { req.send().await.unwrap().status() }
    };

    // Trang trên thiết bị theo trình duyệt, thiếu header thì theo app trên máy tính
    for (accept, lang) in [
        (Some("vi-VN,vi;q=0.9"), "vi"),
        (Some("en-US,en;q=0.9"), "en"),
        (Some("fr-FR"), "en"),
        (None, "vi"),
    ] {
        let html = page("/", accept).await;
        assert!(html.contains(&format!("<html lang=\"{lang}\"")), "{accept:?}");
        assert!(html.contains("src=\"/i18n.js\""));
    }

    // Bảng điều phối chỉ theo lựa chọn trên máy tính, không theo Accept-Language
    assert!(page("/host", Some("en-US")).await.contains("<html lang=\"vi\""));
    assert_eq!(set_language("fr").await, StatusCode::BAD_REQUEST);
    assert_eq!(set_language("en").await, StatusCode::OK);
    assert_eq!(*changes.lock().unwrap(), vec![Lang::En]);
    assert!(page("/host", Some("vi-VN")).await.contains("<html lang=\"en\""));
    assert!(page("/", Some("vi-VN")).await.contains("<html lang=\"vi\""));
    let info: Value = serde_json::from_str(&page("/api/host/info", None).await).unwrap();
    for ep in info["endpoints"].as_array().unwrap() {
        assert!(!has_vietnamese(ep["label"].as_str().unwrap()));
    }

    // QR đã dùng và OTP sai báo lỗi theo ngôn ngữ của thiết bị
    let qr_token = server.get_auth_snapshot().await.qr_token;
    let scan_url = format!("{base_url}/?auth={qr_token}");
    let scanned = client.get(&scan_url).send().await.unwrap();
    assert_eq!(scanned.status(), StatusCode::FOUND);
    let cookie = scanned.headers()["set-cookie"].to_str().unwrap();
    let cookie = cookie.split(';').next().unwrap().to_string();
    for (accept, used_title, wrong_otp) in [
        ("en-US", "QR code already used", "Incorrect OTP (4 left)"),
        ("vi-VN", "Mã QR này đã được dùng", "Mã OTP không đúng (còn 3 lần)"),
    ] {
        let used = client
            .get(&scan_url)
            .header("accept-language", accept)
            .send()
            .await
            .unwrap();
        assert_eq!(used.status(), StatusCode::GONE);
        assert!(used.text().await.unwrap().contains(used_title));

        let rejected: Value = client
            .post(format!("{base_url}/api/auth"))
            .header("accept-language", accept)
            .header("cookie", &cookie)
            .json(&json!({ "otp": "000000" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(rejected["error"], wrong_otp);
    }

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[tokio::test]
async fn server_stop_closes_host_socket_so_panel_can_reconnect() {
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-stop-{}", std::process::id()));
    let server = start_box_server(ServerOptions {
        port: 0,
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        ..ServerOptions::default()
    })
    .await
    .expect("start server");

    let (mut host_ws, _) = connect_async(format!("ws://127.0.0.1:{}/ws?role=host", server.port))
        .await
        .expect("connect host ws");
    let _initial_state = timeout(Duration::from_secs(3), host_ws.next())
        .await
        .unwrap();

    timeout(Duration::from_secs(3), server.stop())
        .await
        .expect("stop must not hang on an open host socket");

    let closed = timeout(Duration::from_secs(3), async {
        while let Some(Ok(msg)) = host_ws.next().await {
            if matches!(msg, Message::Close(_)) {
                break;
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "host socket still open after server stopped");

    let _ = std::fs::remove_dir_all(cache_dir);
}

#[tokio::test]
async fn server_removes_only_stale_uploads() {
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-uploads-{}", std::process::id()));
    let uploads = cache_dir.join("uploads");
    std::fs::create_dir_all(&uploads).unwrap();
    let write_aged = |name: &str, days: u64| {
        let path = uploads.join(name);
        let file = std::fs::File::create(&path).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(days * 86_400))
            .unwrap();
        path
    };
    let stale = write_aged("cu.pptx", 8);
    let recent = write_aged("moi.pptx", 6);

    let server = start_box_server(ServerOptions {
        port: 0,
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        ..ServerOptions::default()
    })
    .await
    .expect("start server");
    assert!(!stale.exists());
    assert!(recent.exists());

    let stale_later = write_aged("cu-2.pptx", 8);
    let res = Client::new()
        .post(format!("http://127.0.0.1:{}/api/host/upload-pptx", server.port))
        .header("X-File-Name", "deck.pptx")
        .body(build_minimal_pptx(&[("Trang Một", &["A"], "")]))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!stale_later.exists());
    assert!(recent.exists());
    assert!(uploads.join("deck.pptx").exists());

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[tokio::test]
async fn host_panel_shows_app_info_and_opens_only_known_links() {
    let cache_dir = std::env::temp_dir().join(format!("pb-rust-about-{}", std::process::id()));
    let server = start_box_server(ServerOptions {
        port: 0,
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: cache_dir.clone(),
        ..ServerOptions::default()
    })
    .await
    .expect("start server");
    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = Client::new();

    let info: Value = client
        .get(format!("{base_url}/api/host/info"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    // Bộ cài lấy phiên bản từ tauri.conf.json, hộp thoại lấy từ Cargo.toml: hai nơi phải khớp nhau
    let tauri_conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    assert_eq!(info["app"]["version"], tauri_conf["version"]);
    assert_eq!(info["app"]["author"], env!("CARGO_PKG_AUTHORS"));

    for body in [json!({ "link": "https://example.com" }), json!({})] {
        let res = client
            .post(format!("{base_url}/api/host/open-link"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    server.stop().await;
    let _ = std::fs::remove_dir_all(cache_dir);
}

#[test]
fn trusted_device_store_persists_hashes_and_honours_suspend_forget_and_expiry() {
    let t0 = 1_700_000_000_000u64;
    let dir = std::env::temp_dir().join(format!("pb-rust-trust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut store = TrustedDeviceStore::load(Some(&dir));
    let phone = store.remember(None, "iPhone · Safari", t0);
    let tablet = store.remember(None, "iPad · Safari", t0);
    let phone_id = store.verify(Some(&phone), t0).unwrap();
    assert_eq!(store.verify(None, t0), None);
    assert_eq!(store.verify(Some("doan-mo"), t0), None);

    // Tệp chỉ chứa mã băm và chỉ người dùng hiện tại đọc được
    let file = dir.join("trusted_devices.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(!saved.contains(&phone) && !saved.contains(&tablet));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // Mở lại app vẫn nhận ra thiết bị cũ
    let mut store = TrustedDeviceStore::load(Some(&dir));
    assert_eq!(store.verify(Some(&phone), t0), Some(phone_id.clone()));

    // Nhập lại OTP thì đổi token, không sinh thêm dòng
    let phone_new = store.remember(Some(&phone), "iPhone · Safari", t0 + 1);
    assert_eq!(store.list(t0 + 1).len(), 2);
    assert_eq!(store.verify(Some(&phone), t0 + 1), None);
    assert_eq!(store.verify(Some(&phone_new), t0 + 1), Some(phone_id.clone()));

    // Bị ngắt thì phải quét lại QR mới vào được
    store.suspend_all();
    assert_eq!(store.verify(Some(&phone_new), t0 + 1), None);
    assert!(store.resume_after_scan(Some(&phone_new), t0 + 1));
    assert!(store.verify(Some(&phone_new), t0 + 1).is_some());
    assert_eq!(store.verify(Some(&tablet), t0 + 1), None);

    assert!(store.forget(&phone_id));
    assert!(!store.forget(&phone_id));
    assert!(!store.resume_after_scan(Some(&phone_new), t0 + 1));

    assert!(store.resume_after_scan(Some(&tablet), t0 + TRUSTED_DEVICE_TTL_MS - 1));
    assert!(!store.resume_after_scan(Some(&tablet), t0 + TRUSTED_DEVICE_TTL_MS));

    std::fs::write(&file, "{ hỏng").unwrap();
    assert!(TrustedDeviceStore::load(Some(&dir)).list(t0).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn trusted_scan_skips_otp_only_for_the_current_qr() {
    let t0 = 1_700_000_000_000u64;
    let mut mgr = AuthManager::new(AuthConfig::default(), t0);
    let token = mgr.trusted.remember(None, "Android · Chrome", t0);
    let qr = mgr.get_snapshot(t0).0.qr_token;

    // Không ràng buộc IP: router cấp địa chỉ khác vẫn vào được
    assert!(matches!(
        mgr.authorize(None, Some(&token), "10.0.0.9", t0),
        Some(DeviceCredential::Trusted(_))
    ));
    mgr.trusted.suspend_all();
    assert_eq!(mgr.authorize(None, Some(&token), "10.0.0.9", t0), None);

    assert!(!mgr.accept_trusted_scan("ma-la", Some(&token), t0));
    assert!(!mgr.accept_trusted_scan(&qr, None, t0));
    assert!(!mgr.accept_trusted_scan(&qr, Some("token-la"), t0));
    assert_eq!(mgr.authorize(None, Some(&token), "10.0.0.9", t0), None);

    assert!(mgr.accept_trusted_scan(&qr, Some(&token), t0));
    assert!(mgr.authorize(None, Some(&token), "10.0.0.9", t0).is_some());
    let (snap, _) = mgr.get_snapshot(t0);
    assert_ne!(snap.qr_token, qr);
    assert_eq!(snap.pairing_status, PairingStatus::Active);
    assert!(matches!(
        mgr.consume_qr_token(&qr, "10.0.0.9", t0).0,
        ConsumeQrOutcome::AlreadyUsed
    ));
}

#[test]
fn device_labels_are_recognizable() {
    let ios = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko)";
    let mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
    assert_eq!(device_label(&format!("{ios} Version/18.0 Mobile/15E148 Safari/604.1"), false), "iPhone · Safari");
    assert_eq!(device_label(&format!("{ios} CriOS/130.0 Mobile/15E148 Safari/604.1"), false), "iPhone · Chrome");
    assert_eq!(device_label(mac, true), "iPad · Safari");
    assert_eq!(device_label(mac, false), "Mac · Safari");
    assert_eq!(
        device_label("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36", false),
        "Android · Chrome"
    );
    assert_eq!(device_label("", false), "Web");
}

/// Ghép nối có nhớ thiết bị: giữ kết nối khi QR tự đổi, ngắt được, quét lại không cần OTP, quên được.
#[tokio::test]
async fn trusted_device_survives_qr_rotation_and_can_be_disconnected_or_forgotten() {
    let fake_now = Arc::new(AtomicU64::new(1_700_000_000_000));
    let clock_clone = fake_now.clone();
    let root = std::env::temp_dir().join(format!("pb-rust-trusted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config_dir = root.join("config");
    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig {
            initial_otp: Some("246800".to_string()),
            ..AuthConfig::default()
        },
        enable_powerpoint_polling: false,
        enable_live_modules: false,
        cache_dir: root.join("cache"),
        config_dir: Some(config_dir.clone()),
        clock_fn: Some(Arc::new(move || clock_clone.load(Ordering::SeqCst))),
        ..ServerOptions::default()
    })
    .await
    .expect("start trusted device test server");
    let base_url = format!("http://127.0.0.1:{}", server.port);
    let ws_url = format!("ws://127.0.0.1:{}/ws", server.port);
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let post = |path: &str, body: Value| {
        let req = client.post(format!("{base_url}{path}")).json(&body);
        async move { req.send().await.unwrap() }
    };
    let get_json = |path: &str, cookie: &str| {
        let req = client
            .get(format!("{base_url}{path}"))
            .header("Cookie", cookie);
        async move { req.send().await.unwrap().json::<Value>().await.unwrap() }
    };
    let connect = |cookie: &str| {
        let mut req = ws_url.as_str().into_client_request().unwrap();
        req.headers_mut().insert("Cookie", cookie.parse().unwrap());
        async move { connect_async(req).await.unwrap().0 }
    };

    // Trang web lạ trên máy tính không được tự bật chế độ nhớ thiết bị
    let forged = client
        .post(format!("{base_url}/api/host/settings"))
        .header("Origin", "https://evil.example")
        .json(&json!({ "rememberDevices": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(forged.status(), StatusCode::FORBIDDEN);
    let info = get_json("/api/host/info", "").await;
    assert_eq!(info["settings"]["rememberDevices"], false);
    let res = post("/api/host/settings", json!({ "rememberDevices": true })).await;
    assert_eq!(res.status(), StatusCode::OK);

    let qr = server.get_auth_snapshot().await.qr_token;
    let scan = client.get(format!("{base_url}/?auth={qr}")).send().await.unwrap();
    let challenge = scan.headers()["set-cookie"].to_str().unwrap();
    let challenge = challenge.split(';').next().unwrap().to_string();
    let paired = client
        .post(format!("{base_url}/api/auth"))
        .header("Cookie", &challenge)
        .header("User-Agent", "Mozilla/5.0 (Macintosh) Version/18.0 Safari/605.1.15")
        .json(&json!({ "otp": "246800", "tablet": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(paired.status(), StatusCode::OK);
    let trusted_header = paired
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("pb_trusted="))
        .expect("pb_trusted cookie")
        .to_string();
    for attr in ["HttpOnly", "SameSite=Strict", "Max-Age=7776000"] {
        assert!(trusted_header.contains(attr), "{attr}");
    }
    let trusted = trusted_header.split(';').next().unwrap().to_string();

    // Chỉ cần cookie dài hạn là vào được, kể cả sau khi phiên 12 giờ đã hết
    fake_now.fetch_add(24 * 60 * 60 * 1000, Ordering::SeqCst);
    let session = get_json("/api/session", &trusted).await;
    assert_eq!(session["trusted"], true);
    let mut ws = connect(&trusted).await;
    recv_message(&mut ws, "box_status").await;
    ws.send(Message::Text(
        json!({ "type": "device_battery", "percent": 55, "charging": true }).to_string(),
    ))
    .await
    .unwrap();

    // Mã QR hết hạn và tự đổi, hoặc người dùng tạo mã mới: thiết bị vẫn điều khiển bình thường
    fake_now.fetch_add(10 * 60 * 1000, Ordering::SeqCst);
    get_json("/api/host/info", "").await;
    post("/api/host/rotate-pairing", json!({})).await;
    ws.send(Message::Text(json!({ "type": "timer_start" }).to_string()))
        .await
        .unwrap();
    loop {
        let state = recv_message(&mut ws, "state").await;
        if state["state"]["timer"]["status"] == "running" {
            break;
        }
    }
    let info = get_json("/api/host/info", "").await;
    let device = &info["trustedDevices"][0];
    assert_eq!(device["label"], "iPad · Safari");
    assert_eq!(device["connected"], true);
    assert_eq!(device["battery"], json!({ "percent": 55, "charging": true }));

    // Ngắt kết nối phải ngắt thật: chỉ vào lại được sau khi quét QR, và không cần OTP
    post("/api/host/revoke-sessions", json!({})).await;
    assert_eq!(recv_close_code(&mut ws).await, 4001);
    assert_eq!(get_json("/api/session", &trusted).await["trusted"], false);
    let qr = server.get_auth_snapshot().await.qr_token;
    let rescan = client
        .get(format!("{base_url}/?auth={qr}"))
        .header("Cookie", &trusted)
        .send()
        .await
        .unwrap();
    assert_eq!(rescan.status(), StatusCode::FOUND);
    assert!(rescan.headers().get("set-cookie").is_none());
    assert_eq!(get_json("/api/session", &trusted).await["trusted"], true);

    // Quên thiết bị: đóng kết nối, cookie cũ vô dụng, tệp lưu cũng không còn
    let mut ws = connect(&trusted).await;
    recv_message(&mut ws, "state").await;
    let id = info["trustedDevices"][0]["id"].as_str().unwrap();
    post("/api/host/forget-devices", json!({ "deviceId": id })).await;
    assert_eq!(recv_close_code(&mut ws).await, 4001);
    assert_eq!(get_json("/api/session", &trusted).await["trusted"], false);
    let saved = std::fs::read_to_string(config_dir.join("trusted_devices.json")).unwrap();
    assert_eq!(saved, "[]");

    server.stop().await;
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn box_messages_use_the_shapes_the_web_page_reads() {
    let status = BoxStatus {
        device_name: "MacBook".into(),
        user_name: "tinh".into(),
        battery: Some(BatteryStatus {
            percent: 80,
            charging: false,
        }),
    };
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        json!({ "deviceName": "MacBook", "userName": "tinh", "battery": { "percent": 80, "charging": false } })
    );

    let media = MediaState {
        track: Some(MediaTrack {
            source: "Spotify".into(),
            status: PlaybackStatus::Playing,
            title: "Bài hát".into(),
            artist: "Ca sĩ".into(),
            album: String::new(),
            position_ms: Some(1_500),
            duration_ms: None,
            artwork_url: None,
        }),
        volume: Some(40),
        issue: Some(MediaIssue {
            kind: MediaIssueKind::BrowserJavascript,
            app: "Chrome".into(),
        }),
        sampled_at_ms: 7,
    };
    let value = serde_json::to_value(&media).unwrap();
    assert_eq!(value["track"]["status"], "playing");
    assert_eq!(value["track"]["positionMs"], 1_500);
    assert!(value["track"]["durationMs"].is_null());
    assert_eq!(value["issue"], json!({ "kind": "browser-javascript", "app": "Chrome" }));
    assert_eq!(serde_json::from_value::<MediaState>(value).unwrap(), media);

    let weather = json!({
        "place": "Hà Nội", "source": "network", "temperature": 21.5, "apparentTemperature": 20.9,
        "high": 23.9, "low": 16.0, "code": 61, "isDay": false, "fetchedAtMs": 9
    });
    let parsed: WeatherSnapshot = serde_json::from_value(weather.clone()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), weather);
}

#[test]
fn client_messages_reach_the_right_module() {
    let parse = |v: Value| serde_json::from_value::<ClientMessage>(v);
    assert!(matches!(
        parse(json!({ "type": "goto", "slide": 3 })),
        Ok(ClientMessage::Presenter(_))
    ));
    for (msg, action) in [
        (json!({ "type": "media_play_pause" }), MediaAction::MediaPlayPause),
        (json!({ "type": "media_seek", "positionMs": 42_000 }), MediaAction::MediaSeek { position_ms: 42_000 }),
        (json!({ "type": "media_volume", "percent": 30 }), MediaAction::MediaVolume { percent: 30 }),
    ] {
        match parse(msg) {
            Ok(ClientMessage::Media(got)) => assert_eq!(got, action),
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!(matches!(
        parse(json!({ "type": "device_battery", "percent": 9, "charging": false })),
        Ok(ClientMessage::Device(DeviceReport::DeviceBattery { percent: 9, charging: false }))
    ));
    assert!(parse(json!({ "type": "format_disk" })).is_err());
    assert!(parse(json!({ "type": "media_volume", "percent": -5 })).is_err());
}

#[tokio::test]
async fn direct_pwa_claim_pairs_with_otp_and_respects_lock_and_origin() {
    let server = start_box_server(ServerOptions {
        port: 0,
        auth_config: AuthConfig {
            initial_otp: Some("135790".to_string()),
            ..AuthConfig::default()
        },
        config_dir: None,
        enable_live_modules: false,
        ..ServerOptions::default()
    })
    .await
    .unwrap();
    let base_url = format!("http://127.0.0.1:{}", server.port);
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    // Chặn yêu cầu ghép nối giả mạo từ trang web khác (Origin không khớp Host)
    let forged = client
        .post(format!("{base_url}/api/auth/claim-direct"))
        .header("Origin", "https://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(forged.status(), StatusCode::FORBIDDEN);

    // Mở từ Standalone PWA ngoài Màn hình chính: xin mã OTP trực tiếp khi máy tính đang chờ ghép
    let claimed = client
        .post(format!("{base_url}/api/auth/claim-direct"))
        .header("Origin", &base_url)
        .send()
        .await
        .unwrap();
    assert_eq!(claimed.status(), StatusCode::OK);
    let challenge = claimed
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("pb_qr_challenge="))
        .expect("pb_qr_challenge cookie")
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // Nhập đúng OTP 6 số để hoàn tất phiên ghép nối toàn màn hình
    let authed = client
        .post(format!("{base_url}/api/auth"))
        .header("Cookie", &challenge)
        .json(&json!({ "otp": "135790" }))
        .send()
        .await
        .unwrap();
    assert_eq!(authed.status(), StatusCode::OK);

    // Khi đã có thiết bị kết nối (Locked), không cho xin ghép trực tiếp đè lên phiên hiện tại
    let blocked = client
        .post(format!("{base_url}/api/auth/claim-direct"))
        .header("Origin", &base_url)
        .send()
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::CONFLICT);
    let blocked_body: Value = blocked.json().await.unwrap();
    assert_eq!(blocked_body["pairLocked"], true);

    server.stop().await;
}
