import { createApp } from "vue";
import { VueQueryPlugin } from "@tanstack/vue-query";
import ui from "@nuxt/ui/vue-plugin";
import { createPinia } from "pinia";
import App from "./App.vue";
import { queryClient } from "./query/client";
import { router } from "./router";
import "./styles.css";

createApp(App)
  .use(createPinia())
  .use(router)
  .use(ui)
  .use(VueQueryPlugin, { queryClient })
  .mount("#app");
