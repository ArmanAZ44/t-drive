import React from "react";

interface Props {
  step: number;
}

/**
 * Crisp theme-aware vector illustrations for the 5-step my.telegram.org tutorial.
 * Uses CSS variables so illustrations adapt automatically to light & dark themes.
 */
export const TutorialIllustration: React.FC<Props> = ({ step }) => {
  const frame = (children: React.ReactNode) => (
    <svg
      viewBox="0 0 260 156"
      width="100%"
      direction="ltr"
      role="img"
      aria-label={`API setup guide step ${step + 1}`}
      style={{ display: "block", width: "100%", height: "auto", direction: "ltr" }}
    >
      {/* Browser shell */}
      <rect x="4" y="4" width="252" height="148" rx="10" fill="var(--bg-surface-subtle)" stroke="var(--border-strong)" strokeWidth="1.2" />
      <rect x="4" y="4" width="252" height="24" rx="10" fill="var(--bg-surface-hover)" />
      <rect x="4" y="18" width="252" height="10" fill="var(--bg-surface-hover)" />
      <circle cx="18" cy="16" r="3.5" fill="#e56458" opacity="0.85" />
      <circle cx="30" cy="16" r="3.5" fill="#f0b63e" opacity="0.85" />
      <circle cx="42" cy="16" r="3.5" fill="#52b86a" opacity="0.85" />
      <rect x="58" y="9.5" width="144" height="13" rx="6.5" fill="var(--bg-surface)" stroke="var(--border-subtle)" />
      <text x="130" y="18.8" textAnchor="middle" fontSize="8" fill="var(--text-secondary)" fontFamily="Inter, sans-serif">
        my.telegram.org
      </text>
      {children}
    </svg>
  );

  if (step === 0) {
    return frame(
      <>
        <text x="130" y="54" textAnchor="middle" fontSize="11" fontWeight="600" fill="var(--text-primary)" fontFamily="Inter, sans-serif">
          Authorization
        </text>
        <rect x="44" y="66" width="172" height="26" rx="6" fill="var(--bg-input)" stroke="var(--accent)" strokeWidth="1.5" />
        <text x="54" y="83" fontSize="10" fill="var(--text-secondary)" fontFamily="monospace">
          +98 912 345 6789
        </text>
        <rect x="86" y="106" width="88" height="24" rx="6" fill="var(--accent)" />
        <text x="130" y="121.5" textAnchor="middle" fontSize="10" fontWeight="600" fill="var(--text-on-accent)" fontFamily="Inter, sans-serif">
          Next
        </text>
      </>
    );
  }

  if (step === 1) {
    return frame(
      <>
        <rect x="18" y="42" width="106" height="92" rx="8" fill="var(--accent-soft)" stroke="var(--accent-border)" />
        <text x="71" y="62" textAnchor="middle" fontSize="9.5" fontWeight="600" fill="var(--accent)" fontFamily="Inter, sans-serif">
          Telegram App
        </text>
        <rect x="28" y="72" width="86" height="26" rx="6" fill="var(--bg-surface)" stroke="var(--border-subtle)" />
        <text x="71" y="88.5" textAnchor="middle" fontSize="10" fontWeight="700" fill="var(--text-primary)" fontFamily="monospace">
          aB9x2K-7mPq
        </text>
        <text x="71" y="114" textAnchor="middle" fontSize="8" fill="var(--text-tertiary)" fontFamily="Inter, sans-serif">
          Login code (not SMS)
        </text>
        <path d="M128 86 L142 86" stroke="var(--accent)" strokeWidth="2" strokeDasharray="3 2" />
        <rect x="146" y="54" width="96" height="68" rx="8" fill="var(--bg-surface)" stroke="var(--border-subtle)" />
        <rect x="158" y="68" width="72" height="20" rx="5" fill="var(--bg-input)" stroke="var(--accent)" strokeWidth="1.2" />
        <text x="194" y="81.5" textAnchor="middle" fontSize="8.5" fill="var(--text-secondary)" fontFamily="monospace">
          aB9x2K-7mPq
        </text>
        <rect x="164" y="96" width="60" height="17" rx="5" fill="var(--accent)" />
        <text x="194" y="107.5" textAnchor="middle" fontSize="8.5" fontWeight="600" fill="var(--text-on-accent)" fontFamily="Inter, sans-serif">
          Sign In
        </text>
      </>
    );
  }

  if (step === 2) {
    return frame(
      <>
        <text x="28" y="52" fontSize="10.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Inter, sans-serif">
          Your Telegram Core
        </text>
        <rect x="28" y="62" width="204" height="26" rx="6" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.6" />
        <circle cx="44" cy="75" r="5" fill="var(--accent)" />
        <text x="58" y="78.5" fontSize="10" fontWeight="650" fill="var(--accent)" fontFamily="Inter, sans-serif">
          API development tools
        </text>
        <text x="218" y="79" textAnchor="end" fontSize="11" fill="var(--accent)">→</text>
        <rect x="28" y="96" width="204" height="20" rx="5" fill="var(--bg-surface)" stroke="var(--border-subtle)" opacity="0.7" />
        <text x="42" y="109" fontSize="8.5" fill="var(--text-tertiary)" fontFamily="Inter, sans-serif">
          Delete account
        </text>
        <rect x="28" y="122" width="204" height="20" rx="5" fill="var(--bg-surface)" stroke="var(--border-subtle)" opacity="0.7" />
        <text x="42" y="135" fontSize="8.5" fill="var(--text-tertiary)" fontFamily="Inter, sans-serif">
          Log out
        </text>
      </>
    );
  }

  if (step === 3) {
    return frame(
      <>
        <text x="24" y="47" fontSize="9.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Inter, sans-serif">
          Create new application
        </text>
        <text x="24" y="64" fontSize="8" fill="var(--text-secondary)" fontFamily="Inter, sans-serif">App title</text>
        <rect x="86" y="54" width="146" height="17" rx="4" fill="var(--bg-input)" stroke="var(--border-strong)" />
        <text x="93" y="65.5" fontSize="8" fill="var(--text-primary)" fontFamily="monospace">MyCloudDrive</text>

        <text x="24" y="86" fontSize="8" fill="var(--text-secondary)" fontFamily="Inter, sans-serif">Short name</text>
        <rect x="86" y="76" width="146" height="17" rx="4" fill="var(--bg-input)" stroke="var(--border-strong)" />
        <text x="93" y="87.5" fontSize="8" fill="var(--text-primary)" fontFamily="monospace">myclouddrive</text>

        <text x="24" y="108" fontSize="8" fill="var(--text-secondary)" fontFamily="Inter, sans-serif">Platform</text>
        <circle cx="94" cy="105" r="4" fill="var(--accent)" />
        <text x="103" y="108" fontSize="8.5" fill="var(--text-primary)" fontFamily="Inter, sans-serif">Desktop</text>

        <rect x="78" y="120" width="108" height="22" rx="6" fill="var(--accent)" />
        <text x="132" y="134" textAnchor="middle" fontSize="9" fontWeight="600" fill="var(--text-on-accent)" fontFamily="Inter, sans-serif">
          Create application
        </text>
      </>
    );
  }

  return frame(
    <>
      <rect x="20" y="42" width="220" height="72" rx="8" fill="var(--bg-surface)" stroke="var(--border-strong)" />
      <text x="32" y="64" fontSize="8.5" fill="var(--text-secondary)" fontFamily="monospace">App api_id:</text>
      <rect x="104" y="52" width="122" height="18" rx="4" fill="var(--accent-soft)" stroke="var(--accent-border)" />
      <text x="112" y="64" fontSize="8.5" fontWeight="700" fill="var(--accent)" fontFamily="monospace">12345678</text>

      <text x="32" y="92" fontSize="8.5" fill="var(--text-secondary)" fontFamily="monospace">App api_hash:</text>
      <rect x="104" y="80" width="122" height="18" rx="4" fill="var(--accent-soft)" stroke="var(--accent-border)" />
      <text x="112" y="92" fontSize="7.5" fontWeight="700" fill="var(--accent)" fontFamily="monospace">0123abcd...89ef</text>

      <rect x="52" y="123" width="156" height="20" rx="5" fill="var(--danger-bg)" />
      <text x="130" y="136" textAnchor="middle" fontSize="8.5" fontWeight="600" fill="var(--danger)" fontFamily="Inter, sans-serif">
        Keep private — never share!
      </text>
    </>
  );
};
