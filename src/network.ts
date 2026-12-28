import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

export interface NetworkEndpoint {
  interfaceName: string;
  label: string;
  address: string;
  url: string;
}

export function discoverNetworkEndpoints(
  port: number,
  protocol: 'http' | 'https'
): NetworkEndpoint[] {
  const nets = os.networkInterfaces();
  const endpoints: NetworkEndpoint[] = [];

  for (const [iface, infos] of Object.entries(nets)) {
    if (!infos) continue;
    if (/^(awdl|llw|anpi|gif|stf)/i.test(iface)) continue;
    for (const info of infos) {
      if (info.family !== 'IPv4' || info.internal) continue;
      // Bỏ qua dải link-local tự cấp 169.254.x.x không định tuyến được
      if (info.address.startsWith('169.254.')) continue;

      let label = `Mạng nội bộ (${iface})`;
      if (iface.startsWith('bridge')) {
        label = `Hotspot macOS (${iface})`;
      } else if (iface === 'en0') {
        label = 'Wi-Fi / LAN chính (en0)';
      } else if (iface.startsWith('en')) {
        label = `Mạng LAN (${iface})`;
      } else if (iface.startsWith('utun')) {
        label = `VPN / Tunnel (${iface})`;
      }

      endpoints.push({
        interfaceName: iface,
        label,
        address: info.address,
        url: `${protocol}://${info.address}:${port}`,
      });
    }
  }

  // Ưu tiên Hotspot (bridge*) và en0 lên đầu để mã QR chọn đúng mạng điện thoại dễ kết nối nhất
  endpoints.sort((a, b) => {
    const score = (ep: NetworkEndpoint): number => {
      if (ep.interfaceName.startsWith('bridge')) return 0;
      if (ep.interfaceName === 'en0') return 1;
      if (ep.interfaceName.startsWith('en')) return 2;
      return 3;
    };
    return score(a) - score(b);
  });

  return endpoints;
}

export function ensureSelfSignedTls(
  tlsDir: string,
  ipAddresses: string[]
): { key: Buffer; cert: Buffer } {
  fs.mkdirSync(tlsDir, { recursive: true });
  const keyPath = path.join(tlsDir, 'localhost-key.pem');
  const certPath = path.join(tlsDir, 'localhost-cert.pem');
  const sanPath = path.join(tlsDir, 'san.txt');

  const sanEntries = [
    'DNS:localhost',
    'IP:127.0.0.1',
    ...ipAddresses.map((ip) => `IP:${ip}`),
  ].join(',');

  const prevSan = fs.existsSync(sanPath)
    ? fs.readFileSync(sanPath, 'utf8').trim()
    : '';

  if (
    !fs.existsSync(keyPath) ||
    !fs.existsSync(certPath) ||
    prevSan !== sanEntries
  ) {
    execFileSync(
      'openssl',
      [
        'req',
        '-x509',
        '-newkey',
        'ec',
        '-pkeyopt',
        'ec_paramgen_curve:prime256v1',
        '-nodes',
        '-keyout',
        keyPath,
        '-out',
        certPath,
        '-days',
        '365',
        '-subj',
        '/CN=Pocket Presenter Local',
        '-addext',
        `subjectAltName=${sanEntries}`,
      ],
      { stdio: 'ignore' }
    );
    fs.writeFileSync(sanPath, sanEntries, 'utf8');
  }

  return {
    key: fs.readFileSync(keyPath),
    cert: fs.readFileSync(certPath),
  };
}
