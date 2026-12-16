/** The footer's spend (R2.17): which chats count, and when the line is left out. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { monthCost, spendLine } from './spend';

const NOW = new Date(2026, 11, 16, 12);

test('only chats updated this month count, archived or not', () => {
  const chats = [
    { cost: 0.3, updatedAt: new Date(2026, 11, 1, 0, 5).toISOString() },
    { cost: 0.12, updatedAt: new Date(2026, 11, 16, 9).toISOString(), archived: true },
    { cost: 5, updatedAt: new Date(2026, 10, 30, 23, 55).toISOString() },
    { cost: 7, updatedAt: new Date(2025, 11, 16).toISOString() },
  ];
  assert.equal(Math.round(monthCost(chats, NOW) * 100), 42);
});

test('a spend line only when something was spent', () => {
  assert.equal(spendLine(0.42), '$0.42 this month');
  assert.equal(spendLine(12.345), '$12.35 this month');
  assert.equal(spendLine(0), null);
  assert.equal(monthCost([], NOW), 0);
  const lastMonth = [{ cost: 3, updatedAt: new Date(2026, 10, 2).toISOString() }];
  assert.equal(spendLine(monthCost(lastMonth, NOW)), null);
});
