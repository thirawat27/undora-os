// The language, the look, the clock in the bar, and the repair of the wrong layout. Nothing is sent anywhere.
const root = document.documentElement;
const kept = (name) => { try { return localStorage.getItem(name); } catch { return null; } };
const keep = (name, value) => { try { localStorage.setItem(name, value); } catch { /* it is only for this visit then */ } };

const clock = document.querySelector(".bar time");
function tell() {
  const now = new Date();
  const local = root.lang === "th" ? "th-TH-u-ca-buddhist" : "en-GB";
  clock.dateTime = now.toISOString();
  clock.querySelector("b").textContent = now.toLocaleTimeString(local, { hour: "2-digit", minute: "2-digit" });
  clock.querySelector("span").textContent = root.lang === "th"
    ? now.toLocaleDateString(local, { weekday: "long", day: "numeric", month: "long" }) + " " + (now.getFullYear() + 543)
    : now.toLocaleDateString(local, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
}

function speak(language) {
  root.lang = language;
  document.title = language === "th" ? "Undora OS: คอมที่ล้มแล้วลุกเองได้" : "Undora OS: the computer that gets back up";
  tell();
}
document.querySelector("#language").addEventListener("click", () => {
  speak(root.lang === "th" ? "en" : "th");
  keep("language", root.lang);
});
speak(root.lang);
setInterval(tell, 10000);

document.querySelector("#look").addEventListener("click", () => {
  root.dataset.look = root.dataset.look === "dark" ? "light" : "dark";
  keep("look", root.dataset.look);
});

// The same keys on the American and the Thai Kedmanee layout.
const american = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?";
const thai = "_ๅ/-ภถุึคตจขชๆไำพะัีรนยบลฃฟหกดเ้่าสวงผปแอิืทมใฝ%+๑๒๓๔ู฿๕๖๗๘๙๐\"ฎฑธํ๊ณฯญฐ,ฅฤฆฏโฌ็๋ษศซ.()ฉฮฺ์?ฒฬฦ";
function repair(text) {
  const [from, to] = /[\u0e00-\u0e7f]/.test(text) ? [thai, american] : [american, thai];
  return Array.from(text, (letter) => to[from.indexOf(letter)] ?? letter).join("");
}
const field = document.querySelector("#wrong");
const press = () => { field.value = repair(field.value); field.focus(); };
document.querySelector("#repair").addEventListener("click", press);
field.addEventListener("keydown", (event) => {
  if (event.key === "Enter") press();
});

// The bar marks the part of the page that is being read, like a window that is open.
const links = [...document.querySelectorAll('.bar a[href^="#"]')];
const watcher = new IntersectionObserver((parts) => {
  for (const part of parts.filter((part) => part.isIntersecting)) {
    for (const link of links) {
      if (link.hash === "#" + part.target.id) link.setAttribute("aria-current", "true");
      else link.removeAttribute("aria-current");
    }
  }
}, { rootMargin: "-45% 0px -50%" });
for (const link of links) watcher.observe(document.querySelector(link.hash));
