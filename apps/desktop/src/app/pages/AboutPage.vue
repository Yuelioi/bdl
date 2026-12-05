<script setup lang="ts">
import { inject, ref } from 'vue';
import { phoneHeaderKey } from '../../shared/ui/phoneLayout';
import DetailToolbar from '../../shared/features/parse/DetailToolbar.vue';
import AboutContent from '../../shared/features/about/AboutContent.vue';
import SettingsUpdateSection from '../../shared/features/settings/SettingsUpdateSection.vue';
import { useUpdateStore } from '../../shared/stores/update';

defineEmits<{ back: [] }>();
const phone = inject(phoneHeaderKey, ref(false));
const update = useUpdateStore();
</script>
<template>
  <section :class="phone ? 'mobile-page phone-about' : 'page-grid about-page'">
    <DetailToolbar v-if="phone" back-label="返回我的" @back="$emit('back')" />
    <AboutContent :compact="phone">
      <template v-if="!phone && update.supported" #version>
        <div class="about-updates settings-section-body">
          <SettingsUpdateSection />
        </div>
      </template>
    </AboutContent>
  </section>
</template>
<style scoped>
.about-updates :deep(.settings-block) {
  display: grid;
  gap: var(--space-16);
}

.about-page {
  place-content: start center;
  overflow: auto;
  grid-template-columns: minmax(0, 70rem);
}

.phone-about {
  overflow: auto;
  gap: var(--space-16);
}
</style>
