/** What a page of the agent may do. It runs on an address of its own: it cannot use the tool. */
export const SANDBOX = {
  /** While the user tries it. */
  used: "allow-scripts allow-same-origin allow-forms allow-modals allow-popups allow-downloads",
  /** While it is only seen among others: it opens nothing in front of them. */
  seen: "allow-scripts allow-same-origin",
};
