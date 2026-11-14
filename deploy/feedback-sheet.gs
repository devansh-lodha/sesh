/** @OnlyCurrentDoc */

// Google Apps Script for the team's feedback sheet. Sesh posts {"message": "...", "secret": "..."}
// for each note, with no name, and this adds a row with the time and the note.
//
// Create it from inside the sheet (Extensions > Apps Script) so it can reach that sheet, and
// deploy it as a web app that executes as you with access for Anyone. Put the web app address,
// ending in /exec, in SESH_FEEDBACK_URL. To refuse notes from anywhere but Sesh, add a script
// property named SECRET (Project Settings > Script properties) with the same value as
// SESH_FEEDBACK_SECRET on the server.

function doPost(e) {
  const body = JSON.parse((e && e.postData && e.postData.contents) || "{}");
  const expected = PropertiesService.getScriptProperties().getProperty("SECRET");
  if (expected && body.secret !== expected) {
    return ContentService.createTextOutput("refused");
  }
  const note = String(body.message || "").slice(0, 500);
  if (note) {
    // The leading apostrophe keeps a note that starts with "=" as text, never a formula.
    SpreadsheetApp.getActiveSpreadsheet().getSheets()[0].appendRow([new Date(), "'" + note]);
  }
  return ContentService.createTextOutput("ok");
}
