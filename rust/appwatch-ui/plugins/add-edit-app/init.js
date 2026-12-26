//! Add / Edit App dialog plugin — Lane A (temporary bridge).
//! TEMPORARY: replace with native Rune element when available.
//! CommonJS (require/module.exports), not ESM.

const { ctx } = require('rune-plugin-spec');

ctx.AddDialog({
  id: 'add-edit-app',
  title: 'Add / Edit App',
  size: 'Normal', // Normal 480x368, Large 680x600, XLarge 880x680
  fields: [
    { id: 'name', label: 'App name', type: 'text', required: true },
    { id: 'repo_owner', label: 'GitHub owner', type: 'text', required: true },
    { id: 'repo_name', label: 'GitHub repo', type: 'text', required: true },
    { id: 'install_directory', label: 'Install directory', type: 'path' },
    { id: 'executable_name', label: 'Executable name', type: 'text' },
    { id: 'auto_apply_consent', label: 'Auto-apply updates', type: 'boolean', default: false },
    { id: 'allow_unsigned_installer', label: 'Allow unsigned installer', type: 'boolean', default: false },
  ],
  onSubmit: (data) => {
    ctx.CallHost('appwatch.add_tracked_app', data);
    ctx.CloseDialog('add-edit-app');
  },
  onCancel: () => {
    ctx.CloseDialog('add-edit-app');
  },
});

ctx.AddCommand({
  id: 'appwatch.add-edit-app',
  label: 'Add / Edit App',
  bind: 'mod+a',
  onRun: () => {
    ctx.OpenDialog('add-edit-app');
  },
});