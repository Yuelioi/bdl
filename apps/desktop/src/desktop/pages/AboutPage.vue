<script setup lang="ts">
import AboutContent from '../../shared/features/about/AboutContent.vue';
import SettingsUpdateSection from '../../shared/features/settings/SettingsUpdateSection.vue';
import { useUpdateStore } from '../../shared/stores/update';

const update = useUpdateStore();
</script>
<template>
  <section class="page-grid about-page">
    <AboutContent>
      <template v-if="update.supported" #version>
        <div class="about-updates settings-section-body">
          <SettingsUpdateSection />
        </div>
      </template>
    </AboutContent>
  </section>
</template>
<style scoped>
.about-updates {
  padding-block: var(--space-16);
}

.about-updates :deep(.settings-block) {
  display: grid;
  gap: var(--space-12);
}

.about-page {
  align-content: start;
  overflow: auto;
  padding: var(--space-lg);
}

@media (width <= 720px) {
  .about-page {
    padding: 1.5rem;
  }
}
</style>
