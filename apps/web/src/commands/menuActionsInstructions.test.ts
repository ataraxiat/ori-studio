// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  resetInstructionsDialogForTests,
  useInstructionsDialogStore,
} from '../cp-workspace/instructions/instructionsDialogStore';
import { createFileService } from '../platform/fileService';
import { createMenuActionHandler, handleMenuAction, isMenuActionId } from './menuActions';
import { getMenuBarDef, type MenuItemDef } from '../menus/menuDefinition';

const open = () => useInstructionsDialogStore.getState().open;

function actionIds(items: readonly MenuItemDef[]): string[] {
  return items.flatMap((item) =>
    item.type === 'action' ? [item.id] : item.type === 'submenu' ? actionIds(item.items) : []
  );
}

beforeEach(() => resetInstructionsDialogForTests());
afterEach(() => {
  resetInstructionsDialogForTests();
  document.body.replaceChildren();
});

describe('cp.makeInstructions', () => {
  it('is a menu action', () => {
    expect(isMenuActionId('cp.makeInstructions')).toBe(true);
  });

  it('opens the dialog and starts nothing', async () => {
    const handle = createMenuActionHandler({
      workspace: {} as never,
      layout: {} as never,
      fileService: createFileService('web'),
    });
    await expect(handle('cp.makeInstructions')).resolves.toBe(true);
    expect(open()).toBe(true);
    expect(useInstructionsDialogStore.getState().refusal).toBeNull();
  });

  it('is held while another dialog is open, and does not open over it', async () => {
    const barrier = document.createElement('div');
    barrier.setAttribute('data-shortcut-barrier', '');
    document.body.append(barrier);
    await expect(handleMenuAction('cp.makeInstructions')).resolves.toBe(false);
    expect(open()).toBe(false);
  });

  it('has a row in the Crease Pattern menu', () => {
    const creasePattern = getMenuBarDef().find((menu) => menu.label === 'Crease Pattern');
    expect(creasePattern).toBeDefined();
    expect(actionIds(creasePattern!.items)).toContain('cp.makeInstructions');
  });
});
