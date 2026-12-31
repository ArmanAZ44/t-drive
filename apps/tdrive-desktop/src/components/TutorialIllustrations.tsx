import React from "react";

interface Props {
  step: number;
}

/**
 * Larger, high-clarity vector illustrations for the 5-step my.telegram.org tutorial.
 * Always locked to LTR (`direction="ltr"`) so mock browser UI and phone numbers never flip
 * when T-Drive runs in Persian RTL mode.
 */
export const TutorialIllustration: React.FC<Props> = ({ step }) => {
  const frame = (children: React.ReactNode) => (
    <svg
      viewBox="0 0 360 210"
      width="100%"
      direction="ltr"
      role="img"
      aria-label={`API setup guide step ${step + 1}`}
      style={{ display: "block", width: "100%", height: "auto", direction: "ltr" }}
    >
      {/* Fluent browser shell */}
      <rect x="4" y="4" width="352" height="202" rx="12" fill="var(--bg-surface-subtle)" stroke="var(--border-strong)" strokeWidth="1.4" />
      <rect x="4" y="4" width="352" height="32" rx="12" fill="var(--bg-surface-hover)" />
      <rect x="4" y="22" width="352" height="14" fill="var(--bg-surface-hover)" />
      <circle cx="22" cy="20" r="4.5" fill="#e56458" opacity="0.9" />
      <circle cx="38" cy="20" r="4.5" fill="#f0b63e" opacity="0.9" />
      <circle cx="54" cy="20" r="4.5" fill="#52b86a" opacity="0.9" />
      <rect x="78" y="10" width="204" height="20" rx="10" fill="var(--bg-surface-solid)" stroke="var(--border-subtle)" />
      <text x="180" y="23.5" textAnchor="middle" fontSize="10.5" fontWeight="600" fill="var(--text-secondary)" fontFamily="Segoe UI, system-ui, sans-serif">
        https://my.telegram.org
      </text>
      {children}
    </svg>
  );

  if (step === 0) {
    return frame(
      <>
        <text x="180" y="70" textAnchor="middle" fontSize="15" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Authorization
        </text>
        <text x="180" y="88" textAnchor="middle" fontSize="10" fill="var(--text-tertiary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Enter your phone number in international format
        </text>
        <rect x="58" y="102" width="244" height="34" rx="8" fill="var(--bg-input)" stroke="var(--accent)" strokeWidth="1.8" />
        <text x="72" y="124" fontSize="13.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          +98 912 345 6789
        </text>
        <rect x="120" y="150" width="120" height="32" rx="8" fill="var(--accent)" />
        <text x="180" y="171" textAnchor="middle" fontSize="12.5" fontWeight="700" fill="var(--text-on-accent)" fontFamily="Segoe UI, system-ui, sans-serif">
          Next
        </text>
      </>
    );
  }

  if (step === 1) {
    return frame(
      <>
        <rect x="24" y="54" width="148" height="126" rx="10" fill="var(--accent-soft)" stroke="var(--accent-border)" strokeWidth="1.2" />
        <text x="98" y="80" textAnchor="middle" fontSize="12.5" fontWeight="700" fill="var(--accent)" fontFamily="Segoe UI, system-ui, sans-serif">
          Telegram App
        </text>
        <rect x="38" y="96" width="120" height="36" rx="7" fill="var(--bg-surface-solid)" stroke="var(--border-subtle)" />
        <text x="98" y="119" textAnchor="middle" fontSize="13" fontWeight="700" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          aB9x2K-7mPq
        </text>
        <text x="98" y="154" textAnchor="middle" fontSize="10" fill="var(--text-tertiary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Service chat (not SMS)
        </text>
        <path d="M176 116 L196 116" stroke="var(--accent)" strokeWidth="2.5" strokeDasharray="4 3" />
        <rect x="200" y="68" width="136" height="98" rx="10" fill="var(--bg-surface-solid)" stroke="var(--border-card)" />
        <text x="268" y="91" textAnchor="middle" fontSize="10.5" fontWeight="600" fill="var(--text-secondary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Confirmation code
        </text>
        <rect x="216" y="102" width="104" height="26" rx="6" fill="var(--bg-input)" stroke="var(--accent)" strokeWidth="1.5" />
        <text x="268" y="119" textAnchor="middle" fontSize="11" fill="var(--text-primary)" fontFamily="Consolas, monospace">
          aB9x2K-7mPq
        </text>
        <rect x="224" y="136" width="88" height="22" rx="6" fill="var(--accent)" />
        <text x="268" y="151" textAnchor="middle" fontSize="10.5" fontWeight="700" fill="var(--text-on-accent)" fontFamily="Segoe UI, system-ui, sans-serif">
          Sign In
        </text>
      </>
    );
  }

  if (step === 2) {
    return frame(
      <>
        <text x="40" y="68" fontSize="14" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Your Telegram Core
        </text>
        <rect x="40" y="84" width="280" height="38" rx="8" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.8" />
        <circle cx="62" cy="103" r="6" fill="var(--accent)" />
        <text x="80" y="108" fontSize="13.5" fontWeight="700" fill="var(--accent)" fontFamily="Segoe UI, system-ui, sans-serif">
          API development tools
        </text>
        <text x="302" y="108" textAnchor="end" fontSize="15" fontWeight="700" fill="var(--accent)">→</text>
        <rect x="40" y="132" width="280" height="26" rx="7" fill="var(--bg-surface-solid)" stroke="var(--border-subtle)" opacity="0.72" />
        <text x="56" y="149" fontSize="11" fill="var(--text-tertiary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Delete account
        </text>
        <rect x="40" y="164" width="280" height="26" rx="7" fill="var(--bg-surface-solid)" stroke="var(--border-subtle)" opacity="0.72" />
        <text x="56" y="181" fontSize="11" fill="var(--text-tertiary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Log out
        </text>
      </>
    );
  }

  if (step === 3) {
    return frame(
      <>
        <text x="32" y="62" fontSize="13" fontWeight="700" fill="var(--text-primary)" fontFamily="Segoe UI, system-ui, sans-serif">
          Create new application
        </text>
        <text x="32" y="89" fontSize="11" fontWeight="600" fill="var(--text-secondary)" fontFamily="Segoe UI, system-ui, sans-serif">App title</text>
        <rect x="114" y="73" width="212" height="24" rx="6" fill="var(--bg-input)" stroke="var(--border-strong)" />
        <text x="124" y="89" fontSize="11" fill="var(--text-primary)" fontFamily="Consolas, monospace">MyCloudDrive</text>

        <text x="32" y="121" fontSize="11" fontWeight="600" fill="var(--text-secondary)" fontFamily="Segoe UI, system-ui, sans-serif">Short name</text>
        <rect x="114" y="105" width="212" height="24" rx="6" fill="var(--bg-input)" stroke="var(--border-strong)" />
        <text x="124" y="121" fontSize="11" fill="var(--text-primary)" fontFamily="Consolas, monospace">myclouddrive</text>

        <text x="32" y="150" fontSize="11" fontWeight="600" fill="var(--text-secondary)" fontFamily="Segoe UI, system-ui, sans-serif">Platform</text>
        <circle cx="124" cy="146" r="5" fill="var(--accent)" />
        <circle cx="124" cy="146" r="2" fill="var(--text-on-accent)" />
        <text x="136" y="150" fontSize="11.5" fontWeight="600" fill="var(--text-primary)" fontFamily="Segoe UI, system-ui, sans-serif">Desktop</text>

        <rect x="108" y="166" width="144" height="28" rx="7" fill="var(--accent)" />
        <text x="180" y="184" textAnchor="middle" fontSize="11.5" fontWeight="700" fill="var(--text-on-accent)" fontFamily="Segoe UI, system-ui, sans-serif">
          Create application
        </text>
      </>
    );
  }

  return frame(
    <>
      <rect x="28" y="54" width="304" height="104" rx="10" fill="var(--bg-surface-solid)" stroke="var(--border-strong)" strokeWidth="1.2" />
      <text x="44" y="86" fontSize="11.5" fontWeight="600" fill="var(--text-secondary)" fontFamily="Consolas, monospace">App api_id:</text>
      <rect x="148" y="68" width="166" height="27" rx="6" fill="var(--accent-soft)" stroke="var(--accent-border)" />
      <text x="160" y="86" fontSize="12" fontWeight="700" fill="var(--accent)" fontFamily="Consolas, monospace">12345678</text>

      <text x="44" y="129" fontSize="11.5" fontWeight="600" fill="var(--text-secondary)" fontFamily="Consolas, monospace">App api_hash:</text>
      <rect x="148" y="111" width="166" height="27" rx="6" fill="var(--accent-soft)" stroke="var(--accent-border)" />
      <text x="160" y="129" fontSize="10.5" fontWeight="700" fill="var(--accent)" fontFamily="Consolas, monospace">0123abcd...89ef</text>

      <rect x="64" y="168" width="232" height="26" rx="7" fill="var(--danger-bg)" stroke="var(--danger-border)" />
      <text x="180" y="185" textAnchor="middle" fontSize="11" fontWeight="700" fill="var(--danger)" fontFamily="Segoe UI, system-ui, sans-serif">
        Keep private — never share!
      </text>
    </>
  );
};
