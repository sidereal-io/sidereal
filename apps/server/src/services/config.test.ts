import { it } from 'node:test';
import assert from 'node:assert/strict';

delete process.env.DATABASE_URL;
process.env.SQLITE_DB_PATH = ':memory:';
const { configService } = await import('./config');
const { storage } = await import('./storage');

it('reload() makes getConfig read changed settings from storage', async (t) => {
  let apiUrl = 'http://first:8000';
  t.mock.method(storage, 'getAdminSettings', async () => ({ astrometry: { apiUrl } }));
  configService.reload();
  assert.equal((await configService.getAstrometryConfig()).apiUrl, 'http://first:8000');
  apiUrl = 'http://second:8000';
  assert.equal((await configService.getAstrometryConfig()).apiUrl, 'http://first:8000', 'cached until reload');
  configService.reload();
  assert.equal((await configService.getAstrometryConfig()).apiUrl, 'http://second:8000');
});
