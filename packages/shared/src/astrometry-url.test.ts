import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_ASTROMETRY_URL,
  normalizeAstrometryUrl,
  astrometryApiUrl,
  astrometryStatusUrl,
  astrometryAnnotatedUrl,
} from './astrometry-url';

describe('normalizeAstrometryUrl', () => {
  for (const blank of [undefined, null, '', '   ']) {
    it(`uses the default for ${JSON.stringify(blank)}`, () => {
      assert.equal(normalizeAstrometryUrl(blank), 'https://nova.astrometry.net');
    });
  }

  it('strips a trailing slash', () => {
    assert.equal(normalizeAstrometryUrl('http://192.168.1.5:8000/'), 'http://192.168.1.5:8000');
  });

  it('strips a trailing /api', () => {
    assert.equal(normalizeAstrometryUrl('http://host:8000/api'), 'http://host:8000');
    assert.equal(normalizeAstrometryUrl('http://host:8000/api/'), 'http://host:8000');
  });

  it('keeps a reverse-proxy path prefix', () => {
    assert.equal(normalizeAstrometryUrl('https://example.com/astrometry//'), 'https://example.com/astrometry');
  });

  for (const bad of ['ftp://host', 'javascript:alert(1)', 'not a url']) {
    it(`rejects ${bad}`, () => {
      assert.throws(() => normalizeAstrometryUrl(bad));
    });
  }
});

describe('astrometry URL builders', () => {
  it('builds API URLs', () => {
    assert.equal(astrometryApiUrl('http://h:8000', 'jobs/5/calibration'), 'http://h:8000/api/jobs/5/calibration');
  });

  it('builds status URLs', () => {
    assert.equal(astrometryStatusUrl(DEFAULT_ASTROMETRY_URL, 16141301), 'https://nova.astrometry.net/status/16141301');
  });

  it('builds annotated result URLs', () => {
    assert.equal(astrometryAnnotatedUrl('http://h', '7'), 'http://h/annotated_full/7');
  });
});
