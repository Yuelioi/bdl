<script setup lang="ts">
import { softwarePage, usageDisclaimer } from '../features/about/projectInfo';
defineEmits<{ openLink: [url: string] }>();

const links = [
  {
    label: 'GitHub 仓库',
    value: 'github.com/Yuelioi/bdl',
    url: 'https://github.com/Yuelioi/bdl',
    icon: 'i-tabler-brand-github',
  },
  {
    label: '作者 Bilibili',
    value: 'space.bilibili.com/4279370',
    url: 'https://space.bilibili.com/4279370',
    icon: 'i-tabler-brand-bilibili',
  },
];
</script>

<template>
  <div class="usage-notice">
    <button type="button" class="usage-section usage-help" @click="$emit('openLink', softwarePage.url)">
      <UIcon :name="softwarePage.icon" aria-hidden="true" />
      <span class="usage-help-copy"><strong>使用帮助</strong><span>在软件分发站查看 BDL 使用说明与常见问题</span></span>
      <UIcon name="i-tabler-external-link" aria-hidden="true" />
    </button>

    <section class="usage-section usage-section-free">
      <UIcon name="i-tabler-gift" aria-hidden="true" />
      <div>
        <strong>软件免费</strong>
        <p>BDL 软件本体免费，并以 MIT License 发布；官方仓库不设置激活码、会员版或付费解锁。</p>
      </div>
    </section>

    <section class="usage-section usage-section-abuse">
      <UIcon name="i-tabler-shield-exclamation" aria-hidden="true" />
      <div>
        <strong>禁止滥用</strong>
        <p>严禁用于批量搬运、侵权传播、商业盗用、绕过权限或访问控制、恶意刷取接口，以及任何违法用途。</p>
      </div>
    </section>

    <section class="usage-section usage-disclaimer">
      <UIcon name="i-tabler-license" aria-hidden="true" />
      <div><strong>{{ usageDisclaimer.title }}</strong><p>{{ usageDisclaimer.text }}</p></div>
    </section>

    <section class="usage-links" aria-label="作者与项目链接">
      <UButton
        variant="ghost"
        color="neutral"
        :ui="{ base: 'p-0', label: 'contents' }"
        v-for="link in links"
        :key="link.url"
        type="button"
        @click="$emit('openLink', link.url)"
      >
        <UIcon :name="link.icon" class="usage-link-icon" aria-hidden="true" />
        <span class="usage-link-copy">
          <strong>{{ link.label }}</strong>
          <small>{{ link.value }}</small>
        </span>
        <UIcon name="i-tabler-external-link" class="usage-link-arrow" aria-hidden="true" />
      </UButton>
    </section>
  </div>
</template>

<style scoped>
.usage-notice {
  --help-surface: #edf5ff;
  --help-ink: #245e9b;

  display: grid;
  gap: var(--space-12);
}

.usage-section p,
.usage-help-copy > span {
  margin: 0;
  color: var(--color-muted);
  font-size: var(--font-13);
  line-height: 1.65;
}

.usage-section {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: var(--space-10);
  padding: var(--space-12);
  border-radius: var(--radius-8);
}

.usage-section > .iconify {
  width: 1.25rem;
  height: 1.25rem;
  margin-top: 0.0625rem;
}

.usage-section > div,
.usage-help-copy {
  min-width: 0;
  display: grid;
  gap: var(--space-4);
}

.usage-section strong {
  color: var(--color-text-strong);
  font-size: var(--font-13);
}

.usage-section-free {
  background: var(--color-accent-faint);
}

.usage-section-free > .iconify {
  color: var(--color-accent-strong);
}

.usage-section-abuse {
  background: var(--color-danger-soft);
}

.usage-section-abuse > .iconify,
.usage-section-abuse strong {
  color: var(--color-danger);
}

.usage-disclaimer {
  background: var(--color-warning-soft);
}

.usage-disclaimer > .iconify {
  color: var(--color-warning);
}

.usage-help {
  grid-template-columns: auto minmax(0, 1fr) auto;
  width: 100%;
  align-items: center;
  border: 1px solid transparent;
  background: var(--help-surface);
  color: var(--help-ink);
  text-align: start;
  cursor: pointer;
}

.usage-help:is(:hover, :focus-visible) {
  border-color: var(--help-ink);
}

:root[data-theme='dark'] .usage-notice {
  --help-surface: #203249;
  --help-ink: #9bcaff;
}

.usage-help > .iconify:last-child {
  width: 1rem;
  height: 1rem;
}

.usage-links {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-8);
}

.usage-links button {
  min-width: 0;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-10);
  border: 0.0625rem solid var(--color-border);
  border-radius: var(--radius-8);
  background: var(--color-surface);
  color: var(--color-text);
  text-align: left;
  cursor: pointer;
}

.usage-link-icon {
  width: 1.125rem;
  height: 1.125rem;
  color: var(--color-accent-strong);
}

.usage-link-copy {
  min-width: 0;
  display: grid;
  gap: 0.0625rem;
}

.usage-links button strong,
.usage-links button small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.usage-links button strong {
  font-size: var(--font-12);
}

.usage-links button small {
  color: var(--color-muted);
  font-size: var(--font-11);
}

.usage-links .usage-link-arrow {
  width: 0.875rem;
  height: 0.875rem;
  color: var(--color-muted);
}

@media (width <= 520px) {
  .usage-links {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
