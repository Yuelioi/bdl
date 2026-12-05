import { onMounted, onUnmounted, provide } from 'vue';
import { useUiStore, type AppTab } from '../../shared/stores/ui';
import { mobileBackKey, type MobileBackHandler } from './useMobileBack';

export function useAndroidBack() {
  const ui = useUiStore();
  const backHandlers = new Set<{ tab: AppTab; handler: MobileBackHandler; priority: number }>();
  provide(mobileBackKey, (tab, handler, priority) => {
    const entry = { tab, handler, priority };
    backHandlers.add(entry);
    return () => backHandlers.delete(entry);
  });

  const handleAndroidBack = (event: Event) => {
    // Reuse the overlay library's Escape behavior, including non-dismissible dialogs.
    const overlay = document.querySelector('[data-state="open"]:is([role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"])');
    if (overlay) {
      (document.activeElement ?? overlay).dispatchEvent(new KeyboardEvent('keydown', {
        key: 'Escape', code: 'Escape', bubbles: true, cancelable: true,
      }));
      event.preventDefault();
      return;
    }
    const handled = [...backHandlers]
      .filter(({ tab }) => tab === ui.activeTab)
      .sort((left, right) => right.priority - left.priority)
      .some(({ handler }) => handler());
    if (handled) {
      event.preventDefault();
    } else if (ui.activeTab !== 'parse') {
      ui.setTab('parse');
      event.preventDefault();
    }
  };
  onMounted(() => window.addEventListener('bdl:android-back', handleAndroidBack));
  onUnmounted(() => window.removeEventListener('bdl:android-back', handleAndroidBack));
}
