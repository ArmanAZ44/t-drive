import React from "react";

interface BidiTextProps {
  text: string;
  className?: string;
}

/**
 * Splits text on technical LTR tokens (phone numbers, URLs, host:port, API identifiers,
 * paths, error codes, sizes) and wraps every match inside `<span dir="ltr" class="ltr-token">`
 * so Chromium/WebView2 never reorders `+98912...`, `my.telegram.org`, `api_id`, or colons
 * inside Persian RTL prose.
 */
const LTR_TOKEN_RE =
  /(https?:\/\/[^\s)»"']+|\+[0-9][0-9.\-]*|\b\d{1,3}(?:\.\d{1,3}){3}(?::\d+)?\b|\bmy\.telegram\.org\b|\bapi_id\b|\bapi_hash\b|\bFLOOD_WAIT\s*\([^)]*\)|\bFLOOD_WAIT(?:_\d+)?\b|\b(?:TDE1|SOCKS5|MTProxy|WinFsp|DPAPI|SQLite|GPL-3\.0(?:-or-later)?|OFL-1\.1|LGPL-3\.0|MIT\/Apache-2\.0|Argon2id\s*\+\s*XChaCha20-Poly1305|XChaCha20-Poly1305|2FA|E2EE|UTF-8|SHA-256|DC2|SMS|VPN|ERROR|Desktop|Create application|API development tools|App title|Short name|MyCloudDrive|myclouddrive|More info → Run anyway|Saved Messages|Inbox|API)\b|\b[A-Z]:\\?|\b\d+(?:\.\d+)?\s*(?:GiB|MiB|KiB|GB|MB|KB|ms|s)\b|\b12345\b|\btdrive\b|\b0-9\b|\ba-f\b|\bgrammers-mtsender\b|\b0\.12\.0\b|\bXray\b|\bsing-box\b)/g;

export const BidiText: React.FC<BidiTextProps> = ({ text, className }) => {
  const parts: React.ReactNode[] = [];
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  LTR_TOKEN_RE.lastIndex = 0;
  while ((match = LTR_TOKEN_RE.exec(text)) !== null) {
    if (match.index > lastIndex) {
      parts.push(text.slice(lastIndex, match.index));
    }
    const token = match[0];
    parts.push(
      <span key={`${match.index}-${token}`} dir="ltr" className="ltr-token">
        {token}
      </span>
    );
    lastIndex = match.index + token.length;
  }
  if (lastIndex < text.length) {
    parts.push(text.slice(lastIndex));
  }
  return <span className={className}>{parts}</span>;
};
