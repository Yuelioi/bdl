<script setup lang="ts">
import { computed } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import TransferCountBadge from '../shared/ui/TransferCountBadge.vue';
import UiToastHost from '../shared/ui/ToastHost.vue';
import { useUiStore, type AppTab } from '../shared/stores/ui';
import { useUpdateStore } from '../shared/stores/update';
import { isMacPlatform } from '../shared/platform/environment';
import { navItems, useNavigationStatus } from '../shared/features/navigation';
import { useAndroidBack } from '../mobile/app/useAndroidBack';
import { useAppLayout } from './useAppLayout';
import AppAccountMenu from './AppAccountMenu.vue';
import appIcon from '../../src-tauri/icons/128x128.png';

const { mobile } = defineProps<{ mobile: boolean }>();
const { phone, short } = useAppLayout(mobile);
if (mobile) useAndroidBack();
const ui = useUiStore();
const updater = useUpdateStore();
const isMacOs = !mobile && isMacPlatform();
const appWindow = mobile ? null : getCurrentWindow();
const { transferBadgeCount } = useNavigationStatus();
const items = computed(() => phone.value
  ? navItems.filter(item => item.value !== 'about').map(item => item.value === 'settings'
    ? { ...item, label: '我的', icon: 'i-tabler-user' }
    : item)
  : navItems);
const activeNav = computed(() => mobile && !phone.value && ui.activeTab === 'settings' && ui.mobilePersonalPage === 'about'
  ? 'about' : ui.activeTab);

function selectTab(tab: AppTab) {
  if (tab === 'library' && ui.activeTab === tab) ui.libraryHomeRequest++;
  if (!mobile || (tab !== 'settings' && tab !== 'about')) {
    ui.setTab(tab);
    return;
  }
  const open = () => {
    ui.mobileSettingsReturnTab = null;
    ui.mobilePersonalPage = tab === 'about' ? 'about' : 'home';
  };
  if (ui.activeTab === 'settings' && ui.settingsNavigationGuard) ui.settingsNavigationGuard(open);
  else {
    open();
    ui.setTab('settings');
  }
}
</script>
<template>
  <main
    class="app-shell"
    :class="{
      'platform-macos': isMacOs,
      'platform-mobile': mobile,
      'phone-shell': phone,
      'short-landscape': short,
    }"
  >
    <header
      class="app-titlebar"
      :class="{ 'mobile-header': phone }"
      :data-tauri-drag-region="mobile ? undefined : ''"
      @dblclick="appWindow?.toggleMaximize()"
    >
      <div class="titlebar-brand">
        <img class="titlebar-logo" :src="appIcon" alt="" />
        <strong>BDL</strong>
        <span v-if="!phone" class="titlebar-version tabular-nums">v{{ updater.currentVersion }}</span>
      </div>
      <div v-if="mobile" id="mobile-header-tools" />
      <UiToastHost :titlebar="!phone" />
      <div v-if="!phone" class="titlebar-actions" @dblclick.stop>
        <UButton
          variant="ghost"
          color="neutral"
          :ui="{ label: 'contents' }"
          v-if="updater.hasUpdate"
          class="titlebar-update"
          type="button"
          @click="selectTab('about')"
        >
          <UIcon name="i-tabler-arrow-up-circle" aria-hidden="true" />
          可更新至 v{{ updater.availableVersion }}
        </UButton>
        <AppAccountMenu />
        <div v-if="appWindow && !isMacOs" class="window-controls" aria-label="窗口控制">
          <UButton
            variant="ghost"
            color="neutral"
            :ui="{ label: 'contents' }"
            type="button"
            aria-label="最小化"
            @click.stop="appWindow?.minimize()"
          >
            <UIcon name="i-tabler-minus" aria-hidden="true" />
          </UButton>
          <UButton
            variant="ghost"
            color="neutral"
            :ui="{ label: 'contents' }"
            type="button"
            aria-label="最大化或还原"
            @click.stop="appWindow?.toggleMaximize()"
          >
            <UIcon name="i-tabler-square" aria-hidden="true" />
          </UButton>
          <UButton
            variant="ghost"
            color="neutral"
            :ui="{ label: 'contents' }"
            class="close"
            type="button"
            aria-label="关闭"
            @click.stop="appWindow?.close()"
          >
            <UIcon name="i-tabler-x" aria-hidden="true" />
          </UButton>
        </div>
      </div>
    </header>

    <nav class="app-navigation" :class="phone ? 'bottom-nav' : 'side-nav'" aria-label="主导航">
      <div class="nav-list">
        <UButton
          v-for="item in items"
          :key="item.value"
          variant="ghost"
          color="neutral"
          :ui="{ label: 'contents' }"
          class="nav-item"
          :class="{ active: activeNav === item.value, 'workspace-nav-item': !phone }"
          type="button"
          :aria-current="activeNav === item.value ? 'page' : undefined"
          :aria-label="mobile ? item.label : `${item.label} ${item.description}${item.value === 'transfer' && transferBadgeCount > 0 ? ' ' + transferBadgeCount : ''}`"
          :title="mobile ? undefined : `${item.label} · Ctrl+${item.shortcut}`"
          @click="selectTab(item.value)"
        >
          <UIcon :name="item.icon" class="nav-icon" data-nav-icon aria-hidden="true" />
          <span class="nav-copy"><strong>{{ item.label }}</strong></span>
          <TransferCountBadge v-if="item.value === 'transfer'" class="nav-badge" :count="transferBadgeCount" />
        </UButton>
      </div>
    </nav>
    <slot />
  </main>
</template>
<style scoped src="./AppShell.css"></style>
<style src="../mobile/styles/mobile.css"></style>
<style src="./CompactLayout.css"></style>
