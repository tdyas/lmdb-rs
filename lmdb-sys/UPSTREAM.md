The files in `lmdb/libraries/liblmdb` come from `libraries/liblmdb` in
https://github.com/mozilla/lmdb at b7df2cac50fb41e8bd16aab4cc5fd167be9e032a
(LMDB 0.9.24, Git tree 34237e5858580ddd899b0f8f8ab857b3419fa744).

To refresh, replace the directory with the output of
`git -C "$upstream" archive "$revision" libraries/liblmdb | tar -x -C lmdb-sys/lmdb`.
Stage the import and compare the committed subtree from
`git rev-parse HEAD:lmdb-sys/lmdb/libraries/liblmdb` with
`git -C "$upstream" rev-parse "$revision:libraries/liblmdb"`.
Update this record, review the upstream delta and rerun the native symbol and coexistence checks.
