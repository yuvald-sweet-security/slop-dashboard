// Connects the page to the server, and again after the phone slept. `IPC` and `WS_ADDR` come from Dioxus.
const slop = (() => {
  const SLOWEST = 15000;
  const VIEW = "view";
  const page = document.documentElement;
  const address = WS_ADDR;
  let socket;
  let wait = 0;
  let timer;
  let asleep;
  let index;

  const connect = async () => {
    clearTimeout(timer);
    const mine = (socket = { readyState: WebSocket.CONNECTING });
    try {
      // Another version of the server needs other scripts, and another key a new link.
      const answer = await fetch("/");
      const text = await answer.text();
      if (!answer.ok || text !== (index ??= text)) return location.reload();
    } catch {
      if (socket === mine) retry();
      return;
    }
    if (socket !== mine) return;
    const main = document.createElement("div");
    WS_ADDR = `${address}?${sessionStorage.getItem(VIEW) ?? ""}`;
    window.ipc = new IPC(main);
    const ws = (socket = window.ipc.ws);
    ws.addEventListener("message", () => {
      // The old page stays until the new one is there.
      main.id = "main";
      document.getElementById("main").replaceWith(main);
      page.classList.remove("offline");
      wait = 0;
    }, { once: true });
    ws.addEventListener("close", () => socket === ws && retry());
  };
  const retry = () => {
    page.classList.add("offline");
    wait = Math.min(wait * 2 || 500, SLOWEST);
    clearTimeout(timer);
    if (!document.hidden) timer = setTimeout(connect, wait);
  };
  // A connection that broke while the phone slept can still look open.
  const check = () => {
    if (socket.readyState === WebSocket.CONNECTING) return;
    if (socket.readyState !== WebSocket.OPEN) return connect();
    const ws = socket;
    const late = setTimeout(() => {
      if (socket !== ws) return;
      ws.close();
      connect();
    }, 3000);
    ws.addEventListener("message", () => clearTimeout(late), { once: true });
    ws.send("__ping__");
  };
  document.addEventListener("visibilitychange", () => {
    clearTimeout(asleep);
    if (!document.hidden) return check();
    // Nobody looks, so the server doesn't have to keep the page.
    asleep = setTimeout(() => socket.close?.(), 60000);
  });
  addEventListener("pageshow", (event) => event.persisted && check());
  addEventListener("online", check);
  // Dioxus can't stop the browser from sending the form.
  addEventListener("submit", (event) => event.preventDefault(), true);
  connect();

  return {
    keep: (view) => sessionStorage.setItem(VIEW, view),
    open: (url) => {
      const tab = window.open("about:blank", "_blank");
      if (!tab) return void (location.href = url);
      tab.opener = null;
      tab.location.replace(url);
    },
    download: (url) => {
      const link = document.createElement("a");
      link.href = url;
      link.download = "";
      link.click();
    },
  };
})();
