import { addCollection } from '@iconify/vue';
import { createPinia } from 'pinia';
import ui from '@nuxt/ui/vue-plugin';
import { createApp } from 'vue';
import { createMemoryHistory, createRouter } from 'vue-router';
import localIcons from 'virtual:bdl-icon-bundle';

import App from './App.vue';
import { useThemeStore } from './shared/stores/theme';
import './shared/styles/nuxt-ui.css';
import './shared/styles/tokens.css';
import './shared/styles/feedback.css';
import './shared/styles/base.css';

const startupStage = document.getElementById('startup-stage');
if (startupStage) startupStage.textContent = '初始化应用';
addCollection(localIcons);

const app = createApp(App);
const pinia = createPinia();
const router = createRouter({
  history: createMemoryHistory(),
  routes: [{ path: '/', component: { render: () => null } }],
});

app.use(pinia);
app.use(router);
app.use(ui);
if (startupStage) startupStage.textContent = '初始化主题';
const theme = useThemeStore(pinia);
theme.initialize();
if (import.meta.hot) import.meta.hot.dispose(() => theme.dispose());
if (startupStage) startupStage.textContent = '显示主界面';
// Vue normally logs render errors and returns from mount even with no UI.
app.config.throwUnhandledErrorInProduction = true;
app.mount('#app');
app.config.throwUnhandledErrorInProduction = false;
document.getElementById('startup-error')?.remove();
