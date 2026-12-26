//! Batch Import dialog plugin — Lane A (temporary bridge).
//! TEMPORARY: replace with native Rune element when available.
//! CommonJS (require/module.exports), not ESM.

const { ctx } = require('rune-plugin-spec');

ctx.AddDialog({
  id: 'batch-import',
  title: 'Batch Import',
  size: 'Large',
  fields: [
    { id: 'manifest_file', label: 'Manifest file', type: 'file', required: true },
    { id: 'dry_run', label: 'Dry run (validate only)', type: 'boolean', default: true },
    { id: 'overwrite_existing', label: 'Overwrite existing apps', type: 'boolean', default: false },
  ],
  onSubmit: (data) => {
    ctx.CallHost('appwatch.batch_import', data);
    ctx.CloseDialog('batch-import');
  },
  onCancel: () => {
    ctx.CloseDialog('batch-import');
  },
});

ctx.AddCommand({
  id: 'appwatch.batch-import',
  label: 'Batch Import',
  bind: 'mod+shift+i',
  onRun: () => {
    ctx.OpenDialog('batch-import');
  },
});