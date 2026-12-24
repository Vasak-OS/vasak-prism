<script lang="ts">
/** El `id` del listbox del panel, para que el campo diga que lo maneja. */
export const ACTION_LIST_ID = 'prism-actions';

/** El `id` de cada acción, para `aria-activedescendant`. */
export function actionOptionId(index: number): string {
	return `${ACTION_LIST_ID}-${index}`;
}
</script>

<script setup lang="ts">
/**
 * El panel de acciones secundarias de una fila (#75).
 *
 * Lo abre Ctrl+K sobre la fila marcada y lista lo que se puede hacer con ella
 * además de apretar Enter: copiar la ruta de un archivo, mostrarlo en el gestor,
 * copiar una dirección web. Es el panel ⌘K de Raycast con la forma de VasakOS.
 *
 * El foco no se mueve del campo de búsqueda —como en toda la ventana, por el
 * `mousedown.prevent`—: la vista enruta las teclas y este panel sólo recibe qué
 * acciones hay y cuál está marcada, y avisa cuando se elige o se apunta a una. Así
 * la navegación con flechas, el Enter y el Escape viven en un solo lugar.
 *
 * La forma es la de Once UI con el color del esquema del sistema (decisión 8): se
 * flota sobre la lista con `ui-float`, el canto de la ventana y la sombra de
 * elevación, y cada fila es la `ListRow` de la librería con su velo de selección.
 * Nada de colores literales ni de la paleta de Once UI.
 */
import { useI18n } from '@vasakgroup/tauri-plugin-i18n';
import { ListRow, ThemeIcon } from '@vasakgroup/vue-libvasak';
import type { AccionSecundaria } from '@/servicios/busqueda';

defineProps<{
	actions: AccionSecundaria[];
	selected: number;
}>();

defineEmits<{ choose: [index: number]; point: [index: number] }>();

const { t } = useI18n();
</script>

<template>
  <!-- Flota sobre la lista, pegado abajo. `ui-float` es la superficie opaca de la
       librería; el canto (`window-border`) y la sombra (`shadow-surface-l`) salen
       del esquema del sistema, no de valores literales (decisión 8). -->
  <div
    class="border-t border-ui-line-weak bg-ui-float"
    @mousedown.prevent>
    <!-- El encabezado nombra el panel: una lista de acciones sin título se
         confunde con la de resultados. -->
    <p class="px-4 pt-2 pb-1 text-xs font-medium uppercase tracking-wide text-tx-muted">
      {{ t('lanzador.accionesTitulo') }}
    </p>

    <!-- Sin acciones no se deja un panel mudo: se dice que no hay más que hacer
         con esta fila (decisión 2: nunca roto, nada que parezca que falló). -->
    <p
      v-if="actions.length === 0"
      class="px-4 pb-3 text-sm text-tx-muted">
      {{ t('lanzador.accionesVacio') }}
    </p>

    <div
      v-else
      :id="ACTION_LIST_ID"
      class="max-h-[40vh] overflow-y-auto px-2 pb-2"
      role="listbox">
      <!-- `mouseenter` va en la caja y no en `ListRow`, que no lo declara: con
           `strictTemplates` un evento que el componente no declara es un error de
           tipos (igual que en `ResultRow`). El `click`, que sí declara, va en la
           fila. -->
      <div
        v-for="(action, index) in actions"
        :key="action.id"
        @mouseenter="$emit('point', index)">
        <ListRow
          :id="actionOptionId(index)"
          role="option"
          :aria-selected="index === selected"
          :selected="index === selected"
          :title="t(action.etiqueta)"
          truncate
          @click="$emit('choose', index)">
          <template #leading>
            <ThemeIcon :name="action.icono" :size="20" type="symbol" tint />
          </template>
        </ListRow>
      </div>
    </div>
  </div>
</template>
