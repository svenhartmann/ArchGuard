<?php
use PDO;

function f($pdo, $t) {
    $pdo->query("SELECT * FROM $t WHERE id = 1");
}
