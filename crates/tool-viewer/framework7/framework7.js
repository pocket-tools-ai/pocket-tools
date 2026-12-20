// What the viewer's page takes of Framework7, which the app's own dialogs
// are made with: its core, and the dialog. `just viewer-framework7` bundles
// it, and its styles, next to the page.
import Framework7 from 'framework7/lite';
import Dialog from 'framework7/components/dialog';

Framework7.use([Dialog]);

export default Framework7;
