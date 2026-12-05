<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import UiDialog from '../../ui/Dialog.vue';
import UiButton from '../../ui/Button.vue';
import { formatNumbers, readNumbers } from './videoList';

const open = defineModel<boolean>({ required: true });
const props = defineProps<{
  total: number;
  selected: number[];
  page: number[];
  paged: boolean;
  available: Set<number>;
  busy: boolean;
  status: string;
  error: string;
  partial: boolean;
}>();
const emit = defineEmits<{
  apply: [numbers: Set<number>];
  cancel: [];
  edit: [];
  loadAll: [fill: (numbers: Set<number>) => void];
}>();
const input = ref('');
watch(open, (value) => {
  if (value) input.value = formatNumbers(props.selected);
});
watch(input, () => emit('edit'));
const draft = computed(() => readNumbers(input.value, props.total));
const missing = computed(() => Array.from(draft.value.numbers).some((n) => !props.available.has(n)));
function changePage(invert: boolean) {
  const next = new Set(draft.value.numbers);
  for (const n of props.page) {
    if (invert && next.has(n)) next.delete(n);
    else next.add(n);
  }
  input.value = formatNumbers(next);
}
function selectAll() {
  if (props.partial)
    emit('loadAll', (numbers) => {
      input.value = formatNumbers(numbers);
    });
  else input.value = props.total === 1 ? '1' : '1-' + props.total;
}
function apply() {
  if (!props.busy && !draft.value.error) emit('apply', draft.value.numbers);
}
</script>

<template>
  <UiDialog
    v-model="open"
    title="选择视频"
    workspace-icon="i-tabler-list-check"
    :description="(partial ? '已加载 ' : '共 ') + total + ' 个视频'"
    :dismissible="!busy"
    :show-close="!busy"
  >
    <div class="selection-form">
      <div class="shortcuts">
        <UiButton
          v-if="paged || partial"
          size="compact"
          variant="secondary"
          :disabled="busy || !!draft.error"
          @click="changePage(false)"
        >
          <UIcon name="i-tabler-checks" />{{ paged ? '本页全选' : '选已加载' }}
        </UiButton>
        <UiButton size="compact" variant="secondary" :disabled="busy" @click="selectAll"
          ><UIcon name="i-tabler-select-all" />全部选择</UiButton
        >
        <UiButton size="compact" variant="secondary" :disabled="busy || !!draft.error" @click="changePage(true)">
          <UIcon name="i-tabler-switch-2" />{{ paged ? '反选本页' : '反选' }}
        </UiButton>
        <UiButton size="compact" variant="secondary" :disabled="busy || !input" @click="input = ''"
          ><UIcon name="i-tabler-x" />清空选择</UiButton
        >
      </div>
      <label class="number-field">
        按序号选择
        <UInput
          v-model="input"
          autofocus
          class="w-full"
          :disabled="busy"
          :aria-invalid="!!draft.error"
          placeholder="例如 1-10, 15, 17"
          autocomplete="off"
          @keydown.enter.prevent="apply"
        />
      </label>
      <span v-if="draft.error || error" class="text-(--color-danger)" role="alert">{{ draft.error || error }}</span>
      <span v-else class="text-(--color-muted)">{{
        status ||
        (missing ? '确定后将加载所选序号所在的页面。' : '输入封面上的序号，用逗号或空格分隔，例如 1-10, 15, 17。')
      }}</span>
    </div>
    <template #footer>
      <output class="mr-auto text-xs"
        >已选
        <strong class="text-(--color-accent-strong)">{{ draft.error ? '—' : draft.numbers.size }}</strong> 个</output
      >
      <UiButton variant="secondary" @click="emit('cancel')">{{ busy ? '停止' : '取消' }}</UiButton>
      <UiButton :disabled="busy || !!draft.error" @click="apply">确定</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.selection-form {
  display: grid;
  gap: var(--space-8);
  font-size: var(--font-12);
}

.shortcuts {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
  margin-bottom: var(--space-8);
}

.number-field {
  display: grid;
  gap: var(--space-8);
  font-size: var(--font-13);
  font-weight: 550;
}
</style>
