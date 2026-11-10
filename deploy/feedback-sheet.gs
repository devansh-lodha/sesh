/** @OnlyCurrentDoc */

// Google Apps Script for the team's feedback sheet. Sesh posts {"message": "..."} for each
// note, with no name, and this adds a row with the time and the note.
//
// Create it from inside the sheet (Extensions > Apps Script) so it can reach that sheet,
// deploy it as a web app that executes as you with access for Anyone, and put the web app
// address, ending in /exec, in SESH_FEEDBACK_URL.

function doPost(e) {
  const body = JSON.parse((e && e.postData && e.postData.contents) || "{}");
  const note = String(body.message || "").slice(0, 500);
  if (note) {
    // The leading apostrophe keeps a note that starts with "=" as text, never a formula.
    SpreadsheetApp.getActiveSpreadsheet().getSheets()[0].appendRow([new Date(), "'" + note]);
  }
  return ContentService.createTextOutput("ok");
}
