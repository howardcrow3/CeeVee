/** The sections in the left navigation, in order. Settings is in the account menu. */
export const sections = [
  { href: '/', label: 'Home', icon: 'house' },
  { href: '/profile', label: 'Profile', icon: 'user' },
  { href: '/job-types', label: 'Job types', icon: 'target' },
  { href: '/companies', label: 'Companies', icon: 'buildings' },
  { href: '/jobs', label: 'Jobs', icon: 'briefcase' },
  { href: '/applications', label: 'Applications', icon: 'kanban' },
  { href: '/inbox', label: 'Inbox', icon: 'envelope' },
  { href: '/network', label: 'Network', icon: 'users-three' },
  { href: '/documents', label: 'Documents', icon: 'files' }
] as const;

/** True when `path` is inside the section at `href`. */
export function isCurrent(href: string, path: string): boolean {
  return href === '/' ? path === '/' : path === href || path.startsWith(href + '/');
}
