<?php
use PDO;

function f($pdo, $t) {
    $pdo->query(<<<SQL
        SELECT * FROM {$t} WHERE id = 1
        SQL);
}
