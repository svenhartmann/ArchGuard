<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('flights', function (Blueprint $table) {
            $table->id();
        });

        Schema::table(
            'users',
            function (Blueprint $table) {
                $table->integer('votes');
            }
        );

        Schema::rename('old_name', 'new_name');
        Schema::connection('sqlite')->create('conn_table', function (Blueprint $table) {
        });
        // Schema::create('in_comment', fn () => 1);
        $sql = 'Schema::create("in_string")';
    }

    public function down(): void
    {
        Schema::drop('flights');
        Schema::dropIfExists('legacy');
    }
};
