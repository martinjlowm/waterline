// Keeps the fields Waterline reads, and drops entries without any watering interval.
import { readFileSync } from 'node:fs';

const FIELDS = [
  'id',
  'typeName',
  'commonExamples',
  'careTips',
  'springInterval',
  'summerInterval',
  'fallInterval',
  'winterInterval',
  'lightPreference',
  'plantToxicity',
  'category',
];
const INTERVALS = FIELDS.filter((field) => field.endsWith('Interval'));

const [, ...plants] = JSON.parse(readFileSync(0, 'utf8'));
const kept = plants
  .filter((plant) => INTERVALS.some((interval) => plant[interval] !== null))
  .map((plant) => Object.fromEntries(FIELDS.map((field) => [field, plant[field]])));
process.stdout.write(`${JSON.stringify(kept)}\n`);
