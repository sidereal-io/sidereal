import { z } from 'zod';

export const DEFAULT_ASTROMETRY_URL = 'https://nova.astrometry.net';

const INVALID_MESSAGE = 'Astrometry API URL must be an http or https URL';

/**
 * Normalizes the Astrometry.net API base URL from admin settings.
 * Blank means nova.astrometry.net. The result has no trailing slash and no `/api` suffix.
 */
export const astrometryUrlSchema = z
  .string()
  .nullish()
  .transform((input, ctx) => {
    const trimmed = (input ?? '').trim();
    if (!trimmed) return DEFAULT_ASTROMETRY_URL;

    let url: URL;
    try {
      url = new URL(trimmed);
    } catch {
      ctx.addIssue({ code: 'custom', message: INVALID_MESSAGE });
      return z.NEVER;
    }
    if (url.protocol !== 'http:' && url.protocol !== 'https:') {
      ctx.addIssue({ code: 'custom', message: INVALID_MESSAGE });
      return z.NEVER;
    }

    const path = url.pathname.replace(/\/+$/, '').replace(/\/api$/, '').replace(/\/+$/, '');
    return `${url.origin}${path}`;
  });

export function normalizeAstrometryUrl(input: string | null | undefined): string {
  return astrometryUrlSchema.parse(input);
}

export function astrometryApiUrl(base: string, path: string): string {
  return `${base}/api/${path}`;
}

export function astrometryStatusUrl(base: string, submissionId: string | number): string {
  return `${base}/status/${submissionId}`;
}

export function astrometryAnnotatedUrl(base: string, jobId: string | number): string {
  return `${base}/annotated_full/${jobId}`;
}
