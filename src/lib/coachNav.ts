import { useStore } from "./store";
import { navigate } from "./router";

/**
 * Send a command or error message to the offline Linux Coach. Closes any
 * terminal/desktop overlay so the explanation is visible right away.
 */
export function explainInCoach(text: string): void {
  const cleaned = text.trim().slice(0, 12000);
  if (!cleaned) return;
  useStore.setState({
    coachDraft: cleaned,
    displayVm: null,
    terminalVm: null,
  });
  navigate({ name: "coach" });
}
