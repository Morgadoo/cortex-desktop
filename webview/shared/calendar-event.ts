/** A floating local event, with no attendees, invitations or remote writes. */
export function eventFile(title: string, date: string, time: string) {
  const summary = title.replace(/([\\,;])/g, '\\$1').replace(/\r\n?|\n/g, '\\n');
  const stamp = new Date().toISOString().replace(/[-:]/g, '').split('.')[0];
  return [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//Cortex//Desktop//EN',
    'BEGIN:VEVENT',
    `UID:${crypto.randomUUID()}`,
    `DTSTAMP:${stamp}Z`,
    `DTSTART:${date.replace(/-/g, '')}T${time.replace(':', '')}00`,
    'DURATION:PT1H',
    `SUMMARY:${summary}`,
    'END:VEVENT',
    'END:VCALENDAR',
    '',
  ].join('\r\n');
}
