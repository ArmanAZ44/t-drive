import type { AppLanguage, WinFspRepairResult } from "../types";
import { getTranslations } from "../i18n";

export function formatWinFspRepairMessage(
  lang: AppLanguage,
  res: WinFspRepairResult
): { tone: "alert-success" | "alert-warning" | "alert-danger" | "alert-info"; text: string } {
  const s = getTranslations(lang).wizard.step2;
  switch (res.status) {
    case "ok":
      return { tone: "alert-success", text: s.repairOk };
    case "reboot_required":
      return { tone: "alert-warning", text: s.repairReboot };
    case "cancelled":
      return { tone: "alert-warning", text: s.repairCancelled };
    case "busy":
      return { tone: "alert-warning", text: s.repairBusy };
    case "missing_bundle":
      return { tone: "alert-danger", text: s.repairMissingBundle };
    case "hash_mismatch":
      return { tone: "alert-danger", text: s.repairHashMismatch };
    case "unsupported":
      return { tone: "alert-info", text: s.repairUnsupported };
    case "failed":
    default:
      return {
        tone: "alert-danger",
        text: s.repairFailed
          .replace("{code}", String(res.exit_code ?? "unknown"))
          .replace("{log}", res.log_path ?? "—"),
      };
  }
}
