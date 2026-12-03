<script setup lang="ts">
import { useAboutPage } from './useAboutPage';
import { usageDisclaimer } from './projectInfo';
import SettingsCard from '../settings/SettingsCard.vue';
import UiButton from '../../ui/Button.vue';
import appIcon from '../../../../src-tauri/icons/128x128.png';
const { version, links, openLink } = useAboutPage();
defineProps<{ compact?: boolean; canCheckUpdates?: boolean }>();
const emit = defineEmits<{ checkUpdates: [] }>();
</script>
<template>
  <section class="about-content" :class="{ 'is-compact': compact }">
    <header class="about-identity" :class="{ 'workspace-surface': !compact }">
      <img :src="appIcon" alt="" />
      <div>
        <h1>BDL</h1>
        <p>Bilibili Download Lab</p>
        <p class="about-description">解析、选择和下载 Bilibili 内容。</p>
      </div>
    </header>
    <div class="about-columns">
      <div class="about-release">
        <slot name="version">
          <div class="about-version" :class="{ 'workspace-surface': !compact }">
            <span><span class="about-version-label">当前版本</span> v{{ version }}</span>
            <UiButton v-if="canCheckUpdates" size="compact" variant="secondary" @click="emit('checkUpdates')">
              <UIcon name="i-tabler-refresh" class="size-4" aria-hidden="true" />
              检查更新
            </UiButton>
          </div>
        </slot>
      </div>
      <div class="about-resources">
        <SettingsCard framed class="about-help" title="帮助与链接" icon="i-tabler-link">
          <div class="about-links">
            <UButton
              v-for="link in links"
              :key="link.url"
              class="about-link"
              variant="ghost"
              color="neutral"
              :ui="{ label: 'contents' }"
              @click="openLink(link.url)"
            >
              <UIcon :name="link.icon" class="link-icon" aria-hidden="true" />
              <span><strong>{{ link.label }}</strong><small>{{ link.value }}</small></span>
              <UIcon name="i-tabler-external-link" class="external-icon" aria-hidden="true" />
            </UButton>
            <UButton
              v-if="!compact"
              class="about-link"
              variant="ghost"
              color="neutral"
              :ui="{ label: 'contents' }"
              @click="openLink('https://github.com/Yuelioi/bdl/issues/new/choose')"
            >
              <UIcon name="i-tabler-message-report" class="link-icon" aria-hidden="true" />
              <span><strong>反馈问题</strong><small>在 GitHub 提交问题</small></span>
              <UIcon name="i-tabler-external-link" class="external-icon" aria-hidden="true" />
            </UButton>
          </div>
        </SettingsCard>
        <SettingsCard framed class="about-disclaimer-card" :title="usageDisclaimer.title" icon="i-tabler-license">
          <p class="about-disclaimer">{{ usageDisclaimer.text }}</p>
        </SettingsCard>
      </div>
    </div>
  </section>
</template>
<style scoped>
.about-content {
  width: 100%;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-self: start;
  gap: var(--space-16);
  container-type: inline-size;
  color: var(--color-text);
}

.about-columns {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: var(--space-16);
}

.about-release,
.about-resources {
  display: grid;
  min-width: 0;
  gap: var(--space-12);
}

@container (width < 44rem) {
  .about-columns {
    grid-template-columns: minmax(0, 1fr);
  }
}

@container (width >= 44rem) {
  .about-content:not(.is-compact) .about-resources {
    display: contents;
  }

  .about-content:not(.is-compact) .about-help {
    grid-area: 1 / 2 / span 2;
  }
}

.about-disclaimer {
  margin: 0;
  color: var(--color-muted);
  font-size: var(--font-13);
  line-height: 1.7;
}

.is-compact .about-disclaimer-card :deep(.settings-card-heading) {
  background: var(--color-warning-soft);
}

.about-identity {
  position: relative;
  overflow: hidden;
  min-height: 6.25rem;
  padding: var(--space-16) clamp(4.25rem, 20%, 8rem) var(--space-16) var(--space-16);
  display: flex;
  align-items: center;
  gap: 0.875rem;
}

.is-compact .about-identity {
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-12);
  background: var(--detail-surface);
}

.about-identity.workspace-surface {
  gap: var(--space-16);
  padding: 1.25rem min(28%, 13rem) 1.25rem 1.25rem;
}

.about-identity.workspace-surface::after {
  width: min(28%, 12rem);
}

.about-content:not(.is-compact) :is(.about-release, .about-resources) {
  gap: var(--space-16);
}

.about-identity::after {
  content: '';
  position: absolute;
  right: 0;
  bottom: 0;
  width: min(26%, 8rem);
  aspect-ratio: 416 / 262;
  background: url('../../../assets/2233-sleeve.webp') right bottom / contain no-repeat;
  clip-path: polygon(0 100%, 100% 14%, 100% 100%);
  pointer-events: none;
}

.about-identity img {
  width: 2.75rem;
  height: 2.75rem;
}

.about-identity h1 {
  margin: 0;
  font-size: var(--font-18);
  font-weight: 600;
}

.about-identity.workspace-surface img {
  width: 3.5rem;
  height: 3.5rem;
}

.about-identity.workspace-surface h1 {
  font-family: var(--font-display);
  font-size: 1.5rem;
  line-height: 1.2;
  font-weight: 700;
}

.about-identity p,
.about-description {
  margin: 0.25rem 0 0;
  color: var(--color-muted);
  font-size: var(--font-13);
}

.about-description {
  margin-top: var(--space-6);
}

.about-version {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 1.5rem;
  margin: 0;
  padding: var(--space-12) var(--space-16);
  font-size: var(--font-13);
  font-variant-numeric: tabular-nums;
}

.about-version-label {
  color: var(--color-muted);
  margin-inline-end: var(--space-12);
}

.about-links {
  display: grid;
  margin: calc(-1 * var(--space-12)) calc(-1 * var(--space-16)) calc(-1 * var(--space-16));
}

.about-content:not(.is-compact) .about-links {
  margin: 0;
  gap: var(--space-4);
}

.about-link {
  min-width: 0;
  min-height: 3.5rem;
  display: grid;
  grid-template-columns: 1.5rem minmax(0, 1fr) 1rem;
  align-items: center;
  gap: var(--space-12);
  padding: var(--space-8) var(--space-16);
  border: 0;
  border-bottom: 1px solid var(--color-border);
  border-radius: 0;
  text-align: left;
}

.about-link:last-child {
  border-bottom: 0;
  border-radius: 0 0 var(--radius-8) var(--radius-8);
}

.about-link > span:not(.iconify) {
  min-width: 0;
  display: grid;
  gap: 0.25rem;
}

.about-link strong {
  font-size: var(--font-13);
  font-weight: 500;
}

.about-link small {
  overflow: hidden;
  color: var(--color-muted);
  font-size: var(--font-12);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.link-icon {
  width: 1.125rem;
  height: 1.125rem;
  color: var(--color-accent-strong);
}

.external-icon {
  width: 1rem;
  height: 1rem;
  color: var(--color-muted);
}

.is-compact .about-version {
  gap: var(--space-8);
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.is-compact .about-link {
  min-height: 3.5rem;
  gap: var(--space-8);
  padding-block: var(--space-8);
}

.about-content:not(.is-compact) .about-link {
  padding-inline: var(--space-12);
  border: 1px solid var(--workspace-edge);
  border-radius: var(--radius-12);
  background: var(--detail-surface);
}

.about-content:not(.is-compact) .about-link:is(:hover, :focus-visible) {
  border-color: var(--color-accent);
  background: var(--color-accent-faint);
}
</style>
