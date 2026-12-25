<script setup lang="ts">
import { ref } from 'vue';
import { runtimeChecks } from '../../api/tauri';
import type { InlineNotice } from '../../stores/feedback';
import UiButton from '../../ui/Button.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import { writeClipboardText } from '../../utils/clipboard';
import SettingsCard from '../settings/SettingsCard.vue';
import { runtimeReport, runtimeReportText, type RuntimeReport } from './runtimeReport';

const report = ref<RuntimeReport>();
const pending = ref<'check' | 'copy'>();
const notice = ref<InlineNotice>();
const copyFailed = ref(false);
const copied = ref(false);

async function load() {
  pending.value = 'check';
  notice.value = undefined;
  copyFailed.value = false;
  copied.value = false;
  try {
    const checks = await runtimeChecks();
    report.value = runtimeReport(checks);
    if (checks.loggedIn == null || !checks.settings || (checks.environment.os !== 'android' && !checks.health)) {
      notice.value = { tone: 'danger', message: '部分项目未能检查，可刷新重试。' };
    } else if (checks.health && checks.health.ffmpeg.status !== 'ready') {
      notice.value = { tone: 'warning', message: 'FFmpeg 不可用。要合并音视频，请在「高级 → FFmpeg」中选择可执行文件并保存。' };
    }
  } catch {
    report.value = undefined;
    notice.value = { tone: 'danger', message: '未能读取系统信息，请重试。' };
  } finally {
    pending.value = undefined;
  }
}

async function copy() {
  if (!report.value) return;
  pending.value = 'copy';
  copyFailed.value = false;
  copied.value = false;
  try {
    await writeClipboardText(runtimeReportText(report.value));
    copied.value = true;
  } catch {
    copyFailed.value = true;
  } finally {
    pending.value = undefined;
  }
}
</script>

<template>
  <SettingsCard title="应用自检">
    <p class="settings-note">查看系统、WebView、本地登录状态和下载环境。自检使用已保存的设置，不含用户名和文件路径，不会自动上传。</p>
    <div class="flex flex-wrap gap-2">
      <UiButton v-if="report" :disabled="!!pending" @click="copy">
        <UIcon :name="copied ? 'i-tabler-check' : 'i-tabler-copy'" class="size-4" aria-hidden="true" />
        {{ copied ? '已复制' : '复制自检报告' }}
      </UiButton>
      <UiButton variant="secondary" :disabled="!!pending" @click="load">
        <UIcon :name="report || notice ? 'i-tabler-refresh' : 'i-tabler-devices'" class="size-4" aria-hidden="true" />
        {{ pending === 'check' ? '检查中' : report ? '刷新' : notice ? '重试' : '开始自检' }}
      </UiButton>
      <UiButton v-if="report" variant="ghost" :disabled="!!pending" @click="report = undefined; notice = undefined; copyFailed = false">收起</UiButton>
    </div>
    <UiInlineNotice v-if="notice" :tone="notice.tone">{{ notice.message }}</UiInlineNotice>
    <UiInlineNotice v-if="copyFailed" tone="danger">复制失败，请选中下方的自检报告手动复制。</UiInlineNotice>
    <div v-if="report" class="grid min-w-0 select-text grid-cols-1 gap-3 text-(length:--font-13) leading-5 tabular-nums md:grid-cols-2">
      <div v-for="section in report" :key="section.title" class="min-w-0 rounded-lg bg-muted p-3">
        <h4 class="mb-2 font-semibold">{{ section.title }}</h4>
        <dl class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1.5">
          <template v-for="row in section.rows" :key="row.label">
            <dt class="text-muted">{{ row.label }}</dt>
            <dd class="m-0 wrap-anywhere">{{ row.value }}</dd>
          </template>
        </dl>
      </div>
    </div>
  </SettingsCard>
</template>
