{
  const AFTER = 10 * 60 * 1000;
  const page = document.documentElement;
  let timer;
  const wake = () => {
    page.classList.remove("idle");
    clearTimeout(timer);
    timer = setTimeout(() => page.classList.add("idle"), AFTER);
  };
  for (const event of ["pointermove", "pointerdown", "wheel", "keydown", "focus"]) {
    addEventListener(event, wake, { passive: true });
  }
  wake();
}
