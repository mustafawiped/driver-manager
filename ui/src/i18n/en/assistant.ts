// English text: the assistant pane and its Settings section. See ./index.ts.
import { formatCount } from "../locale";
import { count } from "./util";

export const assistant = {
  // Frame: the header button, the device detail's button, the pane's name.
  name: "Assistant",
  headerTitle: "Ask Claude about this PC's devices, drivers, search results and history",
  askButton: "Ask the assistant",

  // Screen-reader announcements.
  announceSent: "Message sent. Claude is replying.",
  announceReplied: "Claude replied.",
  announceFailed: (message: string) => `Claude could not reply. ${message}`,
  announceReset: "A new conversation started.",

  // The view.
  subBefore: "Claude",
  subAfter:
    " explains devices, drivers, search results, history and logs. It can suggest a plan; you review and confirm it.",
  statusLoading: "Reading the assistant's status…",
  statusError: (message: string) => `The assistant's status could not be read. ${message}`,
  tryAgain: "Try again",
  reset: "New conversation",
  resetTitle: "Forget this conversation, both here and in the app's memory",
  resetBusy: "Available when the reply finishes.",
  resetEmpty: "The conversation is already empty.",
  resetError: (message: string) => `The conversation could not be cleared. ${message}`,

  setupIntro:
    "The assistant is Claude, Anthropic's AI model. You can ask what a device is, why a driver is or is not offered, what a log line means, or what the web says about a problem. It reads what the app knows when it needs to and can suggest an install or a check, which you review and confirm like any other.",
  setupPrivacy:
    "It uses your own Anthropic API key, and what it reads is sent to Anthropic. Settings lists exactly what is sent.",
  setupButton: "Set up the assistant",
  setupBoth: "Turn on the assistant in Settings and add your Anthropic API key.",
  setupEnable: "Turn on the assistant in Settings.",
  setupKey: "Add your Anthropic API key in Settings.",

  emptyLead: "Ask about a device, driver, search result, history entry or log. For example:",
  examples: [
    "Why is there no driver from my PC's maker for my touchpad?",
    "Is the new network driver the search found worth installing?",
    "What went wrong in the last install?",
  ],
  webOn: "Web research is on: Claude can search the web.",
  forgotten:
    "Claude still remembers an earlier conversation from this session that this window no longer shows. Start a new conversation to clear it.",

  conversation: "Conversation",
  you: "You",
  claude: "Claude",
  about: (name: string) => `About: ${name}`,
  removeAboutTitle: (name: string) => `Do not send this message about ${name}`,
  removeAboutLabel: (name: string) => `Remove the “About: ${name}” tag`,

  composeLabel: "Message to the assistant",
  inputLabel: "Message",
  placeholder: "Ask Claude about this PC's drivers",
  hint: "Enter sends. Shift+Enter starts a new line.",
  charactersLeft: (n: number) => `${count(n, "character")} left`,
  noCharactersLeft: "No characters left",
  send: "Send",
  sendBlocked: "Write a message first.",
  stop: "Stop",
  stopping: "Stopping…",
  working: "Claude is working on it…",

  // A reply's steps and endings.
  toolUsed: (name: string) => `Used ${name}`,
  toolUnnamed: "Used a tool",
  searched: (query: string) => `Searched: ${query}`,
  modelSwitched: (from: string, to: string) => `For this reply the model changed from ${from} to ${to}.`,
  sources: "Sources",
  stopRefused: "Claude declined to answer this. Try different words.",
  stopTooLong: "The reply reached its length limit and was cut off. Ask for a shorter reply or one part at a time.",
  stopToolLimit: "Claude stopped after looking things up too many times for one reply. Ask a narrower question.",
  stopCancelled: "You stopped this reply.",
  usage: (input: number, cached: number, output: number, requests: number) =>
    `${count(input, "input token")}${cached > 0 ? ` (${formatCount(cached)} from the cache)` : ""} and ${count(output, "output token")}${requests > 1 ? `, in ${formatCount(requests)} requests` : ""}.`,
  code: "Code",
  codeIn: (language: string) => `Code, ${language}`,

  // Suggestions.
  reviewInstall: "Review the install plan",
  checkHere: "Check on this PC",
  suggestionCheckNote: (n: number) =>
    `A dry run for ${count(n, "driver")}: downloads and checks, changes nothing.`,
  suggestionInstallNote: (n: number) =>
    `${count(n, "driver")}. You see the whole plan, its risks and the restore point before anything runs.`,
  suggestionNoInstalls:
    "Your organization manages the drivers on this PC, or the PC is read-only, so the app installs nothing here.",

  // The Settings section.
  settingsLeadBefore: "A helper that runs on Claude, Anthropic's AI model",
  settingsLeadAfter:
    ". It explains devices, drivers, search results, history and logs, and can research on the web. It can suggest an install or a check, but you always review and confirm it the same way as other plans, and Windows asks for permission separately.",
  sentTitle: "What is sent to Anthropic",
  sentItems: [
    "Your messages.",
    "When Claude asks: the PC's maker and model and the Windows version, device names, hardware IDs, driver versions, search results, history entries and recent log lines.",
    "Never sent: device instance IDs, your user name and the PC's name.",
    "While web research is on, Claude's searches go through Anthropic's web search.",
  ],
  terms:
    "Usage is billed to your Anthropic account at Claude Opus prices. Conversations are kept only in memory and are deleted when the app closes. Turning on the assistant means you agree to this being sent when you use it.",
  enable: "Use the assistant",
  keyTitle: "API key",
  keyLabel: "Anthropic API key",
  keyStored: "A key is saved",
  keyHelp:
    "Create a key in the Anthropic Console: console.anthropic.com, then API Keys. The app stores the key and never shows it again.",
  replace: "Replace",
  remove: "Remove",
  removing: "Removing…",
  removeError: (message: string) => `The key could not be removed. ${message}`,
  save: "Save",
  saving: "Saving…",
  cancel: "Cancel",
  keyEmpty: "Paste your API key first.",
  keyWhitespace: "The key has a space or line break in it. Copy it again from the Anthropic Console.",
  keyPrefix: "This does not look like an Anthropic API key. These keys start with “sk-ant-”.",
  keyShort: "This key is too short. Copy the whole key from the Anthropic Console.",
  webTitle: "Web research",
  webLead:
    "Let Claude search the web and read pages through Anthropic; for example, a vendor's release notes. Takes effect from the next conversation.",
  webSwitch: "Let Claude research on the web",

  // The allow-list row of the assistant's host.
  hostPurpose: "Assistant",
  hostOff: ". Not connected: the assistant is off.",
} as const;
