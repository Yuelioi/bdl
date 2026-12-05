import { computed, onUnmounted, provide, ref, watchEffect } from 'vue';
import { mobileRailLayoutKey } from '../mobile/app/layout';
import { phoneHeaderKey, phoneLayoutKey, shortLandscapeKey } from '../shared/ui/phoneLayout';

// Use the available window for density on both platforms. Only a narrow
// handheld window replaces the sidebar with bottom navigation.
export function useAppLayout(mobile: boolean) {
  const wide = window.matchMedia('(min-width: 768px)');
  const landscape = window.matchMedia('(min-width: 480px) and (max-height: 500px) and (orientation: landscape)');
  const short = ref(landscape.matches);
  const phone = ref(mobile && !wide.matches && !short.value);
  const rail = computed(() => !phone.value);
  const compact = computed(() => phone.value || short.value);
  provide(mobileRailLayoutKey, rail);
  provide(phoneLayoutKey, compact);
  provide(shortLandscapeKey, short);
  provide(phoneHeaderKey, phone);

  const update = () => {
    short.value = landscape.matches;
    phone.value = mobile && !wide.matches && !short.value;
  };
  for (const query of [wide, landscape]) {
    if (query.addEventListener) query.addEventListener('change', update);
    else query.addListener(update);
  }
  watchEffect(() => document.documentElement.classList.toggle('bdl-phone', compact.value));
  onUnmounted(() => {
    for (const query of [wide, landscape]) {
      if (query.removeEventListener) query.removeEventListener('change', update);
      else query.removeListener(update);
    }
    document.documentElement.classList.remove('bdl-phone');
  });
  return { phone, short };
}
