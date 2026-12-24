// Se ejecuta antes de pintar para que el modo oscuro no empiece con un destello claro.
// Es un archivo aparte porque la CSP no permite scripts en línea. Ver `useTheme` en App.tsx.
(function () {
  var theme = "system";
  try {
    theme = JSON.parse(localStorage.getItem("lume-pad-settings")).state.theme;
  } catch (e) {}
  var dark = theme === "dark" || (theme !== "light" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
})();
