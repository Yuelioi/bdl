<script setup lang="ts">
import SettingsEnvironmentSummary from '../../../shared/features/settings/SettingsEnvironmentSummary.vue';
import FfmpegDownloadButton from '../../../shared/ui/FfmpegDownloadButton.vue';
import UiTextField from '../../../shared/ui/TextField.vue';
import UiButton from '../../../shared/ui/Button.vue';
import type { SettingsForm } from '../../../shared/features/settings/useSettingsForm';

const { form } = defineProps<{ form: SettingsForm }>();
const {
  settings,
  settingsFfmpegPath,
  settingsEnvironmentHealth,
  draftChecking,
  draftCheckError,
  checkDraftEnvironment,
} = form;
</script>

<template>
  <div class="grid gap-3">
    <div class="directory-row">
      <UiTextField v-model="settingsFfmpegPath" label="FFmpeg 路径" placeholder="留空时使用系统 FFmpeg" />
      <UiButton variant="secondary" :disabled="settings.loading || settings.saving" @click="settings.chooseFfmpegPath"
        >选择</UiButton>
    </div>
    <SettingsEnvironmentSummary
      :health="settingsEnvironmentHealth"
      :checking="draftChecking"
      @check="checkDraftEnvironment"
      @choose-ffmpeg="settings.chooseFfmpegPath"
      @use-system-ffmpeg="settings.clearFfmpegPath"
    />
    <p v-if="draftCheckError" class="settings-error">{{ draftCheckError }}</p>
    <details class="text-xs leading-5 text-(--color-muted)">
      <summary
        class="cursor-pointer rounded-sm text-(--color-text) border border-transparent focus-visible:border-(--color-accent) focus-visible:outline-none"
      >
        如何配置 FFmpeg
      </summary>
      <div class="mt-3 grid justify-items-start gap-2">
        <p class="m-0">FFmpeg 用于合并视频与音频、转换格式。可从月离软件站下载适合当前系统的版本。</p>
        <FfmpegDownloadButton />
        <ol class="m-0 grid list-decimal gap-2 pl-5">
          <li>
            下载后先解压到固定位置。点击“选择”，选中 bin 文件夹内的 ffmpeg.exe 文件（macOS / Linux 为
            ffmpeg），不要选择文件夹或压缩包。
          </li>
          <li>
            如果已安装 FFmpeg 并加入系统 PATH 环境变量，路径留空即可自动查找。刚修改 PATH 时，请重启 BDL 后再检查。
          </li>
          <li>点击下方“重新检查”，显示“就绪”后点击页面上的“保存”。保存后请保留 FFmpeg 文件及其所在目录。</li>
        </ol>
      </div>
    </details>
  </div>
</template>
