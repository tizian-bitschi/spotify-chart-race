import { execFileSync } from 'node:child_process';

export function web(script: string) {
  return execFileSync('docker', ['compose', 'exec', '-T', 'web', 'sh', '-ec', script], { encoding: 'utf8' });
}
