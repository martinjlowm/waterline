// Writes config.json for `trunk serve`, from the variables in .env.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

writeFileSync(
  join(process.env.TRUNK_STAGING_DIR, 'config.json'),
  JSON.stringify({
    googleClientId: process.env.WATERLINE_GOOGLE_CLIENT_ID ?? '',
    plantnetKey: process.env.WATERLINE_PLANTNET_KEY ?? '',
  }),
);
