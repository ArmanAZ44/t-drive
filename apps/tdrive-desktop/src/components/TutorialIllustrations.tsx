import React from "react";

interface Props {
  step: number; // 0..4
}

/**
 * Windows 11 / Edge-style SVG illustrations for the 5-step my.telegram.org API tutorial.
 * Locked to `direction: ltr` so embedded URLs, phone numbers, and form mockups never flip in RTL.
 */
const WinBrowserFrame: React.FC<{ url: string; children: React.ReactNode }> = ({ url, children }) => (
  <svg
    viewBox="0 0 380 206"
    width="100%"
    direction="ltr"
    style={{ width: "100%", height: "auto", display: "block", direction: "ltr" }}
    role="img"
    aria-label={`Browser mockup showing ${url}`}
  >
    {/* Window frame */}
    <rect x="2" y="2" width="376" height="202" rx="10" fill="var(--bg-surface-solid)" stroke="var(--border-default)" strokeWidth="1" />
    {/* Windows 11 tab strip + caption buttons */}
    <path d="M2 12 A10 10 0 0 1 12 2 H368 A10 10 0 0 1 378 12 V30 H2 Z" fill="var(--bg-surface-subtle)" />
    {/* Active browser tab */}
    <path d="M12 30 V13 A5 5 0 0 1 17 8 H148 A5 5 0 0 1 153 13 V30 Z" fill="var(--bg-surface-solid)" />
    <circle cx="24" cy="19" r="4" fill="var(--accent)" fillOpacity="0.85" />
    <text x="34" y="22.5" fontSize="9.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
      my.telegram.org
    </text>
    {/* Windows caption controls (right side: minimize, maximize, close) */}
    <g stroke="var(--text-secondary)" strokeWidth="1.15" strokeLinecap="round">
      <line x1="306" y1="16" x2="314" y2="16" />
      <rect x="332" y="12" width="8" height="8" rx="1" fill="none" />
      <line x1="357" y1="12" x2="365" y2="20" />
      <line x1="365" y1="12" x2="357" y2="20" />
    </g>
    {/* Address bar row */}
    <rect x="2" y="30" width="376" height="26" fill="var(--bg-surface-solid)" />
    <line x1="2" y1="56" x2="378" y2="56" stroke="var(--border-subtle)" strokeWidth="1" />
    {/* Back / Forward / Refresh arrows */}
    <path d="M18 43 H12 M12 43 L15 40 M12 43 L15 46" stroke="var(--text-tertiary)" strokeWidth="1.2" strokeLinecap="round" fill="none" />
    <rect x="34" y="34" width="332" height="18" rx="9" fill="var(--bg-surface-subtle)" />
    {/* Padlock icon */}
    <rect x="44" y="42" width="7" height="5.5" rx="1" fill="var(--text-secondary)" />
    <path d="M45.5 42 V40 A2 2 0 0 1 49.5 40 V42" stroke="var(--text-secondary)" strokeWidth="1.1" fill="none" />
    <text x="56" y="46" fontSize="9.5" fontWeight="500" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
      {url}
    </text>
    {children}
  </svg>
);

export const TutorialIllustration: React.FC<Props> = ({ step }) => {
  if (step === 0) {
    return (
      <WinBrowserFrame url="https://my.telegram.org">
        <text x="190" y="88" textAnchor="middle" fontSize="14.5" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
          Authorization
        </text>
        <text x="190" y="106" textAnchor="middle" fontSize="10" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
          Enter your phone number in international format
        </text>
        <rect x="78" y="118" width="224" height="30" rx="6" fill="var(--bg-input)" stroke="var(--accent)" strokeWidth="1.6" />
        <text x="92" y="137" fontSize="12.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          +98 912 345 6789
        </text>
        <rect x="136" y="158" width="108" height="28" rx="6" fill="var(--accent)" />
        <text x="190" y="176" textAnchor="middle" fontSize="11.5" fontWeight="600" fill="var(--accent-fg)" fontFamily="Segoe UI, sans-serif">
          Next
        </text>
      </WinBrowserFrame>
    );
  }

  if (step === 1) {
    return (
      <WinBrowserFrame url="https://my.telegram.org/auth">
        {/* Left: Telegram in-app service message */}
        <rect x="20" y="72" width="166" height="114" rx="8" fill="var(--bg-surface-subtle)" stroke="var(--border-subtle)" />
        <text x="34" y="92" fontSize="10" fontWeight="700" fill="var(--accent)" fontFamily="Segoe UI, sans-serif">
          Telegram Service Chat
        </text>
        <text x="34" y="108" fontSize="9.5" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
          Your web login code:
        </text>
        <rect x="34" y="119" width="138" height="30" rx="6" fill="var(--accent-soft)" />
        <text x="103" y="138" textAnchor="middle" fontSize="13.5" fontWeight="700" fill="var(--accent)" fontFamily="Consolas, monospace">
          aB9x2K7mQ1
        </text>
        <text x="34" y="168" fontSize="8.8" fill="var(--text-tertiary)" fontFamily="Segoe UI, sans-serif">
          Check Telegram app (not SMS)
        </text>
        {/* Arrow */}
        <path d="M192 132 H208 M208 132 L203 127 M208 132 L203 137" stroke="var(--accent)" strokeWidth="1.8" strokeLinecap="round" fill="none" />
        {/* Right: Code paste field */}
        <text x="218" y="98" fontSize="10.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
          Confirmation code
        </text>
        <rect x="218" y="108" width="142" height="30" rx="6" fill="var(--bg-input)" stroke="var(--accent)" strokeWidth="1.5" />
        <text x="230" y="127" fontSize="11.5" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          aB9x2K7mQ1
        </text>
        <rect x="218" y="148" width="142" height="28" rx="6" fill="var(--accent)" />
        <text x="289" y="166" textAnchor="middle" fontSize="11" fontWeight="600" fill="var(--accent-fg)" fontFamily="Segoe UI, sans-serif">
          Sign In
        </text>
      </WinBrowserFrame>
    );
  }

  if (step === 2) {
    return (
      <WinBrowserFrame url="https://my.telegram.org">
        <text x="36" y="84" fontSize="13" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
          Your Telegram Core
        </text>
        <rect x="34" y="96" width="312" height="34" rx="7" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.6" />
        <text x="50" y="117" fontSize="12" fontWeight="700" fill="var(--accent)" fontFamily="Segoe UI, sans-serif">
          API development tools
        </text>
        <text x="328" y="117" textAnchor="end" fontSize="13" fontWeight="700" fill="var(--accent)" fontFamily="Segoe UI, sans-serif">
          &rarr;
        </text>
        <rect x="34" y="138" width="312" height="22" rx="5" fill="var(--bg-surface-subtle)" />
        <text x="50" y="153" fontSize="10" fill="var(--text-tertiary)" fontFamily="Segoe UI, sans-serif">
          Delete account
        </text>
        <rect x="34" y="166" width="312" height="22" rx="5" fill="var(--bg-surface-subtle)" />
        <text x="50" y="181" fontSize="10" fill="var(--text-tertiary)" fontFamily="Segoe UI, sans-serif">
          Log out
        </text>
      </WinBrowserFrame>
    );
  }

  if (step === 3) {
    return (
      <WinBrowserFrame url="https://my.telegram.org/apps">
        <text x="26" y="78" fontSize="12" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
          Create new application
        </text>
        <text x="26" y="102" fontSize="10" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
          App title
        </text>
        <rect x="108" y="88" width="246" height="22" rx="5" fill="var(--bg-input)" stroke="var(--border-default)" />
        <text x="118" y="102.5" fontSize="10" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          MyCloudDrive
        </text>
        <text x="26" y="129" fontSize="10" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
          Short name
        </text>
        <rect x="108" y="115" width="246" height="22" rx="5" fill="var(--bg-input)" stroke="var(--border-default)" />
        <text x="118" y="129.5" fontSize="10" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          myclouddrive
        </text>
        <text x="26" y="155" fontSize="10" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
          Platform
        </text>
        <circle cx="115" cy="151" r="4.5" fill="var(--accent)" />
        <circle cx="115" cy="151" r="1.8" fill="var(--accent-fg)" />
        <text x="125" y="154.5" fontSize="10" fontWeight="600" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
          Desktop
        </text>
        <rect x="108" y="166" width="136" height="26" rx="6" fill="var(--accent)" />
        <text x="176" y="183" textAnchor="middle" fontSize="10.5" fontWeight="600" fill="var(--accent-fg)" fontFamily="Segoe UI, sans-serif">
          Create application
        </text>
      </WinBrowserFrame>
    );
  }

  return (
    <WinBrowserFrame url="https://my.telegram.org/apps">
      <text x="26" y="79" fontSize="12" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, sans-serif">
        App configuration
      </text>
      <text x="26" y="106" fontSize="10" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
        App api_id
      </text>
      <rect x="118" y="90" width="236" height="25" rx="5" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.2" />
      <text x="128" y="106.5" fontSize="11.5" fontWeight="700" fill="var(--accent)" fontFamily="Consolas, monospace">
        12345678
      </text>
      <text x="26" y="139" fontSize="10" fill="var(--text-secondary)" fontFamily="Segoe UI, sans-serif">
        App api_hash
      </text>
      <rect x="118" y="123" width="236" height="25" rx="5" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.2" />
      <text x="128" y="139.5" fontSize="9.8" fontWeight="700" fill="var(--accent)" fontFamily="Consolas, monospace">
        a1b2c3d4••••••••••••••9f0e
      </text>
      <rect x="26" y="160" width="328" height="28" rx="6" fill="var(--danger-bg)" stroke="var(--danger-border)" strokeWidth="0.9" />
      <text x="190" y="177.5" textAnchor="middle" fontSize="9.5" fontWeight="600" fill="var(--danger)" fontFamily="Segoe UI, sans-serif">
        Never share these values — treat like a password
      </text>
    </WinBrowserFrame>
  );
};
