<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useAccountStore } from '../shared/stores/account';
import { useUiStore } from '../shared/stores/ui';
import { openExternalUrl } from '../shared/api/tauri';
import { bilibiliUserUrl } from '../shared/utils/bilibiliLinks';
import { coverUrl } from '../shared/utils/coverUrl';
import { isMobilePlatform } from '../shared/platform/environment';

const mobile = isMobilePlatform();
const account = useAccountStore();
const ui = useUiStore();
const avatarLoadFailed = ref(false);
const accountMenuItems = computed(() => {
  const accountAction = {
    label: account.profile.logged_in ? '切换账号' : '登录',
    icon: 'i-tabler-user',
    onSelect: openLoginDialog,
  };
  if (!account.profile.logged_in) return [[accountAction]];
  return [
    [
      {
        label: 'Bilibili 主页',
        icon: 'i-tabler-external-link',
        onSelect: openAccountProfile,
      },
      ...(mobile ? [{
        label: '刷新账号信息',
        icon: 'i-tabler-refresh',
        disabled: account.loading,
        onSelect: () => account.verify(),
      }] : []),
      accountAction,
    ],
    [{ label: '退出登录', icon: 'i-tabler-logout', onSelect: () => account.logout() }],
  ];
});
const openAccountProfile = async () => {
  const url = bilibiliUserUrl(account.profile.mid);
  if (!url) return;
  try {
    await openExternalUrl(url);
  } catch (error) {
    ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
  }
};
const openLoginDialog = () => {
  ui.openLoginDialog();
};

watch(
  () => account.profile.avatar_url,
  () => {
    avatarLoadFailed.value = false;
  },
);
</script>
<template>
  <div class="account-menu">
    <UDropdownMenu
      :items="accountMenuItems"
      :content="{ side: 'bottom', align: 'end', sideOffset: 6, collisionPadding: 8 }"
      :ui="{ content: 'min-w-36' }"
    >
      <UButton
        variant="ghost"
        color="neutral"
        :ui="{ label: 'contents' }"
        class="account-button"
        type="button"
        :aria-label="account.displayName"
        :title="account.displayName"
      >
        <span class="account-avatar" aria-hidden="true">
          <img
            referrerpolicy="no-referrer"
            v-if="account.profile.avatar_url && !avatarLoadFailed"
            :src="coverUrl(account.profile.avatar_url) ?? undefined"
            alt=""
            @error="avatarLoadFailed = true"
          />
          <span v-else-if="account.profile.logged_in">{{ account.avatarLabel }}</span>
          <UIcon v-else name="i-tabler-user" class="size-4" aria-hidden="true" />
        </span>
        <span class="account-name">{{ account.displayName }}</span>
        <UIcon name="i-tabler-chevron-down" class="account-chevron" aria-hidden="true" />
      </UButton>
    </UDropdownMenu>
  </div>
</template>
<style scoped>
.account-menu {
  min-width: 0;
  max-width: min(28vw, 18rem);
}

.account-button {
  width: 100%;
  min-height: 2.25rem;
  display: flex;
  align-items: center;
  gap: var(--space-6);
  padding: var(--space-4) var(--space-8);
  border-radius: var(--radius-8);
  color: var(--color-nav-text);
  font-size: var(--font-13);
  font-weight: 500;
}

.account-button:hover,
.account-button[data-state='open'] {
  background: var(--color-nav-raised);
}

.account-button:focus-visible {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: -2px;
}

.account-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.account-avatar {
  width: 1.75rem;
  height: 1.75rem;
  flex-shrink: 0;
  display: inline-grid;
  place-items: center;
  overflow: hidden;
  border-radius: 50%;
  background: var(--color-accent-soft);
  color: var(--color-accent-strong);
  font-size: var(--font-12);
}

.account-avatar img {
  width: 100%;
  height: 100%;
  display: block;
  object-fit: cover;
}

.account-chevron {
  flex: none;
  width: 0.75rem;
  height: 0.75rem;
  margin-inline-start: auto;
  color: var(--color-muted);
}

@media (width <= 640px) {
  .account-button {
    justify-content: center;
    padding-inline: var(--space-4);
  }

  .account-name,
  .account-chevron {
    display: none;
  }
}
</style>
