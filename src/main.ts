import { createApp } from "vue";
import App from "./App.vue";
import { i18n } from "./i18n";
import { applyTheme, loadTheme } from "./services/theme";
import "./styles.css";

applyTheme(loadTheme());
createApp(App).use(i18n).mount("#app");
