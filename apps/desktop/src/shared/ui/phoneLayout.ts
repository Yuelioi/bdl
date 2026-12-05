import { inject, ref, type InjectionKey, type Ref } from 'vue';

export const phoneLayoutKey: InjectionKey<Readonly<Ref<boolean>>> = Symbol('phoneLayout');

export const phoneHeaderKey: InjectionKey<Readonly<Ref<boolean>>> = Symbol('phoneHeader');

export const shortLandscapeKey: InjectionKey<Readonly<Ref<boolean>>> = Symbol('shortLandscape');

export function useShortLandscape() {
  return inject(shortLandscapeKey, ref(false));
}

export function usePhoneLayout() {
  return inject(phoneLayoutKey, ref(false));
}
