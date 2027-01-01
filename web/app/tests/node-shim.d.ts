// The one function of Node that the tests use, declared here so that the page needs no type package for Node.
declare module 'node:fs' {
  export function readFileSync(path: string): Uint8Array;
}
