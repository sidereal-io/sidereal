import { useQuery } from '@tanstack/react-query';
import { DEFAULT_ASTROMETRY_URL, normalizeAstrometryUrl } from '@shared/astrometry-url';

interface SettingsWithAstrometryUrl {
  astrometry?: { apiUrl?: string | null };
}

/** The configured Astrometry.net base URL, for building result links. Defaults to nova while loading. */
export function useAstrometryUrl(): string {
  const { data } = useQuery<SettingsWithAstrometryUrl>({ queryKey: ['/api/admin/settings'] });
  try {
    return normalizeAstrometryUrl(data?.astrometry?.apiUrl);
  } catch {
    return DEFAULT_ASTROMETRY_URL;
  }
}
