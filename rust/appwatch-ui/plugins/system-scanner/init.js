//! System Scanner dialog plugin — Lane A (temporary bridge).
//! TEMPORARY: replace with native Rune element when available.
//! CommonJS (require/module.exports), not ESM.

const { ctx } = require('rune-plugin-spec');

ctx.AddDialog({
  id: 'system-scanner',
  title: 'System Scanner',
  size: 'Normal',
  fields: [
    { id: 'scan_paths', label: 'Paths to scan', type: 'text', required: true },
    { id: 'recursive', label: 'Scan subdirectories', type: 'boolean', default: true },
    { id: 'deep_scan', label: 'Deep scan (read version from executables)', type: 'boolean', default: false },
  ],
  onSubmit: (data) => {
    ctx.CallHost('appwatch.system_scan', data);
    ctx.CloseDialog('system-scanner');
  },
  onCancel: () => {
    ctx.CloseDialog('system-scanner');
  },
});

ctx.AddCommand({
  id: 'appwatch.system-scanner',
  label: 'System Scanner',
  bind: 'mod+shift+s',
  onRun: () => {
    ctx.OpenDialog('system-scanner');
  },
});