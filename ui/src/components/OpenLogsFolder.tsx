import { FolderOpen } from "lucide-react";
import { useState } from "react";
import type { AppError } from "../bindings/AppError";
import { tr } from "../i18n";
import { api } from "../ipc/api";
import { toAppError } from "../lib/remote";

/** Opens the app's log folder in Explorer (`open_logs_folder`); says so in place if it cannot. */
export function OpenLogsFolder() {
  const [error, setError] = useState<AppError | null>(null);
  const [opening, setOpening] = useState(false);
  return (
    <div className="logs-folder">
      <button
        type="button"
        className="button"
        aria-disabled={opening || undefined}
        onClick={() => {
          if (opening) return;
          setOpening(true);
          setError(null);
          api.openLogsFolder().then(
            () => setOpening(false),
            (e: unknown) => {
              setError(toAppError(e));
              setOpening(false);
            },
          );
        }}
      >
        <FolderOpen />
        {tr.history.openLogsFolder}
      </button>
      {error === null ? null : (
        <p className="logs-folder-error" role="alert">
          {tr.history.folderError(error.message)}
        </p>
      )}
    </div>
  );
}
