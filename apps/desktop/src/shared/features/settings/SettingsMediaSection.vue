<script setup lang="ts">
import SettingsQualitySection from './SettingsQualitySection.vue';
import SettingsCard from './SettingsCard.vue';
import UiIconButton from '../../ui/IconButton.vue';
import type { SettingsForm } from './useSettingsForm';
const { form } = defineProps<{ form: SettingsForm }>();
</script>

<template>
  <SettingsCard title="影音偏好" icon="i-tabler-movie">
    <template #title-actions>
      <UPopover :content="{ align: 'start', sideOffset: 6, collisionPadding: 12 }">
        <UiIconButton icon="?" label="画质与编码说明" size="compact" variant="secondary" />
        <template #content>
          <section class="quality-help" aria-label="画质与编码说明">
            <h4>档位与优先顺序</h4>
            <dl>
              <div>
                <dt>最佳可用</dt>
                <dd>按优先顺序选择首个可用档位。</dd>
              </div>
              <div>
                <dt>手动选档</dt>
                <dd>按所选画质或音质处理；缺少时遵循“指定档位不可用时”的设置。</dd>
              </div>
              <div>
                <dt>编码优先级</dt>
                <dd>先选画质或音质，同档位再按编码顺序选择。</dd>
              </div>
              <div>
                <dt>HDR 和 4K</dt>
                <dd>HDR 轨道可能是 1080P，也可能是 4K。「最佳可用」默认把 HDR 排在 4K 前面。可在单集的「媒体流详情」查看实际分辨率。</dd>
              </div>
              <div>
                <dt>调整顺序</dt>
                <dd>打开“优先顺序”，用上下箭头排序，保存后生效。</dd>
              </div>
            </dl>
          </section>
        </template>
      </UPopover>
    </template>
    <SettingsQualitySection :form="form" />
  </SettingsCard>
</template>

<style scoped>
.quality-help {
  width: min(22rem, calc(100vw - 1.5rem));
  padding: var(--space-16);
  font-size: var(--font-12);
  line-height: 1.65;
}

.quality-help h4 {
  margin: 0 0 var(--space-12);
  font-size: var(--font-13);
}

.quality-help dl,
.quality-help dd {
  margin: 0;
}

.quality-help dl {
  display: grid;
  gap: var(--space-10);
}

.quality-help dt {
  font-weight: 600;
}

.quality-help dd {
  color: var(--color-muted);
}
</style>
