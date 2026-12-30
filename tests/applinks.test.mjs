// Links in a folder an app keeps (web/pagelinks.js, src/sync.rs).
import assert from 'node:assert/strict';
import { resolveAppLink } from '../web/pagelinks.js';

const paths = ['Plan.md', '.shared/wiki-public/plans/trip.md', '.shared/wiki-olive/lab/nas.md', '.shared/wiki-olive/lab/index.md', '.shared/wiki-public/lab/nas.md'];
const at = '.shared/wiki-olive/lab/index.md';
assert.equal(resolveAppLink('@olive/lab/nas.md', paths, at), '.shared/wiki-olive/lab/nas.md');
assert.equal(resolveAppLink('@olive/lab/nas.md#disks', paths, 'Plan.md'), '.shared/wiki-olive/lab/nas.md');
assert.equal(resolveAppLink('/plans/trip.md', paths, at), '.shared/wiki-public/plans/trip.md');
assert.equal(resolveAppLink('lab/nas.md', paths, '.shared/wiki-public/plans/trip.md'), '.shared/wiki-public/lab/nas.md');
assert.equal(resolveAppLink('@sam/lab/nas.md', paths, at), null); // another's folder this person can't see
assert.equal(resolveAppLink('pic.png', paths, at), null);
console.log('ok applinks');
