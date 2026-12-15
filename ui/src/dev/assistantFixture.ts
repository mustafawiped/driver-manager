// A fake assistant backend for the browser preview (D45): timed `AssistantEvent` streams for
// a researched reply with a suggestion, a refusal and a failure. The events go through the
// same Channel and reducer as the real ones. The wording (Turkish, like the UI), versions and
// URLs are made up.
// Not shipped.
import type { AppError } from "../bindings/AppError";
import type { AssistantEvent } from "../bindings/AssistantEvent";
import type { AssistantStatus } from "../bindings/AssistantStatus";
import type { AssistantSuggestion } from "../bindings/AssistantSuggestion";
import type { AssistantUsage } from "../bindings/AssistantUsage";

export type AssistantScenario = "reply" | "refused" | "error";

export const FIXTURE_MODEL = "claude-opus-4-5";

/** What the suggestion points at: the first installable candidate of the preview's search. */
export interface SuggestionTarget {
  candidateId: string;
  deviceName: string;
  version: string | null;
}

export interface FakeReply {
  events: { at: number; event: AssistantEvent }[];
  durationMs: number;
  /** `assistant_send` rejects with this after the stream; `null` when it resolves. */
  error: AppError | null;
}

export function fixtureAssistantStatus(over: Partial<AssistantStatus> = {}): AssistantStatus {
  return { keyConfigured: false, enabled: false, webResearch: true, model: FIXTURE_MODEL, busy: false, turns: 0, ...over };
}

const NETWORK_ERROR: AppError = {
  code: "network",
  message: "Asistan Anthropic'e ulaşamadı. Bağlantıyı denetleyip yeniden deneyin.",
  detail: "api.anthropic.com: connection reset by peer (os error 10054)",
  retriable: true,
};

function usage(input: number, output: number, cacheRead: number, requests: number): AssistantUsage {
  return { inputTokens: input, outputTokens: output, cacheReadTokens: cacheRead, cacheWriteTokens: 0, requests };
}

function replyText(target: SuggestionTarget | null): string {
  const device = target?.deviceName ?? "ağ bağdaştırıcınız";
  const version = target?.version ?? "daha yeni bir sürüm";
  return `## ${device}

Arama, ${device} için Microsoft Update Catalog'da **${version}** sürümünü buldu. Kurulu sürücüden daha yeni ve *Microsoft tarafından imzalanmış* (WHQL).

Kurmadan önce bilmeniz gerekenler:

- Yalnızca Catalog'da var: Windows Update bunu bu bilgisayara sunmuyor.
- Kurulum sırasında bağlantı bir an kopabilir.
- Uygulama önce bir geri yükleme noktası oluşturur; Geçmiş'teki \`Geri al\` ile dönebilirsiniz.

Üreticinin sürüm notlarında şunlar yazıyor:

1. Uykudan sonra bağlantının kopması düzeltildi.
2. Boştayken daha az güç kullanılıyor.
   - Yalnızca Windows 11 24H2 ve sonrasında.

Notlar şurada: https://www.intel.com/content/www/us/en/download/15084/intel-ethernet-adapter-complete-driver-pack.html

\`\`\`text
pnputil /enum-drivers /class Net
\`\`\`

İsterseniz aşağıdaki planı inceleyin. Siz onaylamadan hiçbir şey kurulmaz ve Windows ayrıca izin ister.`;
}

/** Splits text into the small pieces a stream delivers. */
function chunks(text: string): string[] {
  const out: string[] = [];
  for (let i = 0; i < text.length; ) {
    const size = 6 + ((i * 7) % 11);
    out.push(text.slice(i, i + size));
    i += size;
  }
  return out;
}

export function planReply(scenario: AssistantScenario, target: SuggestionTarget | null, webResearch: boolean): FakeReply {
  const events: { at: number; event: AssistantEvent }[] = [{ at: 0, event: { kind: "started" } }];
  const add = (at: number, event: AssistantEvent) => events.push({ at, event });

  switch (scenario) {
    case "refused":
      add(300, { kind: "text", data: "Bu konuda yardımcı olamam." });
      add(700, { kind: "finished", data: { stop: "refused", usage: usage(1830, 12, 0, 1) } });
      return { events, durationMs: 760, error: null };

    case "error":
      add(150, { kind: "progress", data: "Uygulamanın bu bilgisayar hakkında bildikleri okunuyor" });
      add(600, { kind: "toolUsed", data: { tool: "list_devices", detail: "Cihaz listesi okundu" } });
      add(1500, { kind: "failed", data: NETWORK_ERROR });
      return { events, durationMs: 1560, error: NETWORK_ERROR };

    case "reply": {
      add(150, { kind: "progress", data: "Cihaza ve son aramaya bakılıyor" });
      add(500, { kind: "toolUsed", data: { tool: "get_device", detail: "Cihazın ayrıntıları okundu" } });
      add(850, { kind: "toolUsed", data: { tool: "get_search_results", detail: "Arama sonuçları okundu" } });
      let at = 1100;
      if (webResearch) {
        add(at, { kind: "webSearch", data: { query: `${target?.deviceName ?? "Intel Ethernet"} driver ${target?.version ?? ""} sürüm notları`.trim() } });
        add(at + 900, {
          kind: "sources",
          data: [
            { title: "Intel Ethernet Adapter Complete Driver Pack", url: "https://www.intel.com/content/www/us/en/download/15084/intel-ethernet-adapter-complete-driver-pack.html" },
            { title: "Sürüm notları", url: "https://www.intel.com/content/www/us/en/download/15084/release-notes.html" },
          ],
        });
        at += 1100;
      }
      add(at, { kind: "modelSwitched", data: { from: FIXTURE_MODEL, to: "claude-sonnet-4-5" } });
      at += 200;
      for (const piece of chunks(replyText(target))) {
        add(at, { kind: "text", data: piece });
        at += 28;
      }
      if (target !== null) {
        const suggestion: AssistantSuggestion = {
          kind: "install",
          candidateIds: [target.candidateId],
          reason: `${target.deviceName} için ${target.version ?? "daha yeni sürücüyü"} kurun.`,
        };
        add(at + 100, { kind: "suggestion", data: suggestion });
        add(at + 120, {
          kind: "suggestion",
          data: { kind: "check", candidateIds: [target.candidateId], reason: "Ya da önce hiçbir şeyi değiştirmeden paketi denetleyin." },
        });
      }
      add(at + 200, { kind: "finished", data: { stop: "done", usage: usage(4210, 612, 9800, webResearch ? 4 : 3) } });
      return { events, durationMs: at + 260, error: null };
    }
  }
}
