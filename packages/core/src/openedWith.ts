/** The settings in the address the page was opened with (`?sleep=none`), read
 *  as the app starts. The browser preview's sample data loads later, maybe
 *  after a redirect has dropped them. Empty outside a browser, where core
 *  also runs (the MCP server). */
export const openedWith = new URLSearchParams(typeof location === "undefined" ? "" : location.search);
