import { computed } from 'vue';
import { useParseStore } from '../../stores/parse';
import { useSourceParsing } from './useSourceParsing';
import { sourcePartCount } from './parseResultTree';

export function useParseResultWorkspace() {
  const parse = useParseStore();
  const activeSource = computed(() => parse.activeSource);
  const hasRows = computed(() => !!activeSource.value && sourcePartCount(activeSource.value) > 0);
  const parsing = useSourceParsing(activeSource);
  const activeLoading = computed(() => !!parse.loadingBySource.__create__ || parsing.activeLoading.value);
  return { parse, activeSource, hasRows, ...parsing, activeLoading };
}
